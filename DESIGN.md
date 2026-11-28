---
title: Senkron Design System
platform: Windows Desktop (Native Rust egui/eframe) & Android (Jetpack Compose)
language: tr-TR
aesthetic: Calm Tactile Studio Notebook
---

# Design System: Senkron

## 1. Visual Theme & Atmosphere
Senkron embodies a **calm, tactile, studio-grade editorial notebook** aesthetic — warm paper surfaces, crisp charcoal ink, whisper-thin structural borders, and instantaneous LAN feedback without visual clutter.

- **Density:** Daily App Balanced (`5/10`) — generous breathing room around note cards paired with crisp, compact network telemetry in the header.
- **Variance:** Offset Asymmetric (`6/10`) — Desktop pairs a structured filter rail and staggered multi-column card canvas with a dedicated live note editor pane; Mobile adapts into a two-column staggered masonry grid with a floating creation action and bottom-sheet editor.
- **Motion:** Fluid Tactile (`5/10`) — crisp spring transitions (`stiffness: 120, damping: 20`), subtle `-1px` press feedback, and a gentle breathing pulse exclusively on the live LAN connection indicator dot.
- **Core Mood:** Focused, paper-first, distraction-free, engineered for zero-latency multi-transport (USB, Wi-Fi LAN, Remote P2P, Bluetooth) workspace sync between Windows and Android.

---

## 2. Color Palette & Roles

### Core Surfaces & Ink
| Token Name | Descriptive Role | Hex / Value | Usage |
| :--- | :--- | :--- | :--- |
| **Warm Paper Canvas** | Primary app background | `#F7F6F2` | Main window background, Android Scaffold background |
| **Pure Paper Surface** | Default elevated surface | `#FFFFFF` | Top header bar, editor sheet, default note cards, dialogs |
| **Recessed Stone** | Secondary recessed fill | `#EFECE5` | Search input fill, inactive filter chips, peer badge fill, color picker tray |
| **Charcoal Ink** | Primary text & active ink | `#18181B` | Brand wordmark, headings, note titles, active chip fill (never pure `#000000`) |
| **Graphite Body** | Body & prose text | `#3F3F46` | Note card previews, editor body text |
| **Muted Steel** | Secondary metadata & labels | `#71717A` | Timestamps, placeholder text, secondary icons, section headers |
| **Whisper Border** | Hairline structural border | `#E4E2DC` | 1px borders on cards, top bar divider, split-pane divider |
| **Focused Stone Border** | Hover & subtle active border | `#C8C4BA` | Card hover border, secondary button border |

### Singular Brand Accent
| Token Name | Descriptive Role | Hex / Value | Usage |
| :--- | :--- | :--- | :--- |
| **Burnt Terracotta** | Primary singular accent | `#C85A32` | `+ Yeni Not` primary CTA, active pin indicator, focus ring, primary action text links |
| **Terracotta Hover** | Pressed / hover accent | `#B24D28` | Hover & active press state for primary CTA |
| **Terracotta Wash** | Soft accent surface | `#F9EBE5` | Active pinned filter tint, selected device/card subtle highlight |
| **On Accent White** | Text on primary accent | `#FFFFFF` | Label & icon inside `#C85A32` buttons |

### Semantic Telemetry & Destructive States
*(Strictly reserved for LAN status and destructive actions — never used as decorative accents.)*
| Token Name | Descriptive Role | Hex / Value | Usage |
| :--- | :--- | :--- | :--- |
| **Sync Emerald** | Connected LAN dot & text | `#1E7A55` | Live indicator dot and `"Bağlı · X ms"` / `"Anlık Eşitlendi"` text |
| **Sync Emerald Wash** | Connected status pill fill | `#E7F4EE` | Background of connected LAN status pill |
| **Searching Amber** | Discovery / reconnecting text | `#A16207` | `"Wi-Fi Aranıyor..."` status text and dot |
| **Searching Amber Wash** | Discovery status pill fill | `#FEF3C7` | Background of searching / connecting status pill |
| **Crimson Delete** | Destructive action | `#B91C1C` | `"Notu Sil"` icon/label and confirmation action |
| **Crimson Wash** | Destructive hover surface | `#FEE2E2` | Hover tint for delete action |

### Six Tactile Note Card Tints
Every Note Card carries a subtle paper-like fill paired with a dedicated 1px hairline border (`border-width: 1px`) and a swatch dot for the color picker:

| Key | Turkish Label | Card Fill | Card 1px Border | Swatch Dot |
| :--- | :--- | :--- | :--- | :--- |
| `default` | Saf Kağıt | `#FFFFFF` | `#E4E2DC` | `#FFFFFF` (ring `#C8C4BA`) |
| `sand` | Krem Kum | `#FBF6EC` | `#EAE0CC` | `#EFE3C8` |
| `sage` | Adaçayı | `#EEF4EE` | `#D4E2D4` | `#CFE0CF` |
| `slate` | Arduvaz | `#EEF2F6` | `#D5DFEA` | `#CDD9E6` |
| `amber` | Kehribar | `#FDF3DF` | `#EFE0BC` | `#F5DFAA` |
| `rose` | Gül Kurusu | `#FBF0F0` | `#ECD5D5` | `#EFCBCB` |

---

## 3. Typography Rules
All fonts support full Turkish diacritics (`ç, ğ, ı, İ, ö, ş, ü`). `Inter` and generic system serifs are strictly banned.

- **Display & Headings:** `Space Grotesk` — geometric warmth with tight tracking (`-0.02em`), weights `600` (SemiBold) and `700` (Bold). Used for the `Senkron` wordmark, editor note title, and section headers.
- **Body & UI Controls:** `Plus Jakarta Sans` — clean, legible humanist sans-serif (`400` Regular, `500` Medium, `600` SemiBold), relaxed line-height (`1.55`), `65ch` max readable measure inside the editor.
- **Monospace Telemetry:** `JetBrains Mono` — tabular figures (`font-variant-numeric: tabular-nums`), weights `400` and `500`. Used exclusively for LAN latency (`3 ms`), IP/port badges (`192.168.1.110:45872`), sync timestamps (`14:32`), and keyboard shortcut hints.

### Type Scale
| Role | Family | Size (Desktop / Android) | Weight | Line Height | Tracking |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Brand Wordmark** | `Space Grotesk` | `20px` / `20sp` | `700` | `1.2` | `-0.025em` |
| **Editor Note Title** | `Space Grotesk` | `24px` / `22sp` | `600` | `1.25` | `-0.02em` |
| **Section Heading** | `Space Grotesk` | `12px` / `12sp` (uppercase) | `600` | `1.3` | `0.06em` |
| **Card Title** | `Space Grotesk` | `16px` / `15sp` | `600` | `1.35` | `-0.015em` |
| **Card Body Preview** | `Plus Jakarta Sans` | `14px` / `13.5sp` | `400` | `1.55` | `0em` |
| **Editor Body** | `Plus Jakarta Sans` | `15px` / `15sp` | `400` | `1.65` | `0em` |
| **UI Button / Chip** | `Plus Jakarta Sans` | `13px` / `13sp` | `500`–`600` | `1.2` | `0em` |
| **Telemetry / Timestamp** | `JetBrains Mono` | `12px` / `11.5sp` | `500` | `1.3` | `0em` |

---

## 4. Component Stylings

- **Buttons:**
  - *Primary CTA (`+ Yeni Not`):* Burnt Terracotta (`#C85A32`) fill, `#FFFFFF` text, gently rounded (`10px` radius), flat surface (no outer neon glow), subtle `-1px` active press feel. Minimum height `40px` on desktop, `44dp`–`56dp` FAB on Android.
  - *Secondary / Ghost (`IP ile Bağlan`, `Sabitle`, `Sil`):* Recessed Stone (`#EFECE5`) or transparent with `#E4E2DC` hairline border; hover darkens border to `#C8C4BA` or shifts fill to `#E7E3DA`.
- **Status Telemetry Pill:**
  - Pill-shaped (`9999px` radius), `6px 12px` padding, `1px` subtle matching border. Contains a `7px` status dot (subtle pulse when live), Turkish status text (`Bağlı · 3 ms · 192.168.1.110:45872` on Desktop, `Bağlı · 4 ms` on Mobile), in `JetBrains Mono` / `Plus Jakarta Sans`.
- **Note Cards:**
  - Softly rounded (`16px` / `16dp` radius), `1px` tint-matched border, whisper-soft shadow (`0 1px 2px rgba(24, 24, 27, 0.04)`), `16px`–`18px` internal padding.
  - Selected card on Desktop gets a `1.5px` Burnt Terracotta (`#C85A32`) border and subtle `#C85A32` wash shadow (`0 4px 14px rgba(200, 90, 50, 0.10)`).
  - Contains: top row with optional pin icon + small color label/dot, bold title (max 2 lines), body preview (max 4–6 lines), bottom metadata row with `JetBrains Mono` timestamp and source device badge (e.g., `Pixel 8` or `Masaüstü`).
- **Search Input & Filter Chips:**
  - Search bar: Recessed Stone (`#EFECE5`) fill, `10px` radius (`9999px` pill on mobile), `1px` transparent border that switches to `#C85A32` focus ring on focus. Placeholder: `"Notlarda ara..."`.
  - Filter chips (`Tüm Notlar`, `Sabitlenenler`): Pill-shaped (`9999px`), active chip uses `#18181B` Charcoal Ink fill with `#FFFFFF` text; inactive uses `#EFECE5` fill with `#3F3F46` text.
- **Note Editor (Desktop Split Pane & Android Sheet/Screen):**
  - Renders in the active note's own card tint (or `#FFFFFF` default) with seamless inline borderless title & body inputs, a 6-dot tactile color swatch selector, pin toggle button (`Sabitle` / `Sabitlendi`), delete action (`Sil`), and a live `Anlık Eşitlendi` indicator in `#1E7A55`.
- **Empty & Discovery States:**
  - Composed notebook outline illustration (clean SVG line art, zero emojis) with concise Turkish prompt (`"Henüz not yok"` / `"İlk notunuzu oluşturun, aynı Wi-Fi ağındaki cihazlara anında yansısın."`).

---

## 5. Layout Principles & Spacing

- **Spacing Scale:** `4px` base unit (`4, 8, 12, 16, 20, 24, 32, 40`).
- **Desktop Layout (Windows, >= 960px):**
  - Sticky `60px` top header bar (`#FFFFFF` / `rgba(255,255,255,0.92)` with `1px` bottom `#E4E2DC` border): Left = `Senkron` logo mark + live Wi-Fi status pill + `IP ile Bağlan` button; Center = Search bar (`max-width: 360px`); Right = `+ Yeni Not` primary button.
  - Below header (`calc(100dvh - 60px)`): 3-zone studio workspace on `#F7F6F2` canvas:
    1. **Compact Left Rail (`220px`):** Filter links (`Tüm Notlar`, `Sabitlenenler`), connected LAN peers section (`Ağdaki Cihazlar` with device name, platform icon, IP, and RTT ms), and local host info (`Bu Cihaz · :45872`).
    2. **Center Note Grid (`flex: 1`, scrollable):** Grouped into `Sabitlenenler` and `Diğer Notlar` sections using CSS Grid (`grid-template-columns: repeat(auto-fill, minmax(230px, 1fr))`, `gap: 14px`), creating a crisp asymmetric bento/masonry rhythm without 3-equal-column rigidity.
    3. **Right Live Editor Pane (`380px`–`420px`, `#FFFFFF` or active note tint, `1px` left `#E4E2DC` border):** Always-ready inline editor for the selected note with toolbar (6 color swatches, pin toggle, delete, `"Anlık Eşitlendi"` pill), borderless `Space Grotesk` title input, and `Plus Jakarta Sans` body textarea.
- **Mobile Layout (Android):**
  - Clean top app bar (`Warm Paper Canvas #F7F6F2` or `#FFFFFF` surface): `"Senkron"` wordmark on left, live Wi-Fi status pill (`"Bağlı · 4 ms"`) + compact `"IP ile Bağlan"` chip/button on right.
  - Full-width rounded search pill (`"Notlarda ara..."`) + horizontal filter chips (`Tümü`, `Sabitlenenler`, peer count pill).
  - 2-column staggered vertical masonry grid (`LazyVerticalStaggeredGrid`, `10dp`–`12dp` spacing, `16dp` outer padding) with `Sabitlenenler` and `Diğer Notlar` headers.
  - Bottom-right Floating Action Button (`+ Yeni Not`, `#C85A32`, `56dp` height, `16dp` rounded or pill).
  - Tapping a card or FAB opens a full-bleed / modal tactile Note Editor tinted with the note's paper color, bottom toolbar with 6 color dots, pin toggle, delete button, and `"Anlık Eşitlendi"` status badge.
  - Minimum `44dp` (`44px`) touch targets across all mobile interactive controls.

---

## 6. Motion & Interaction
- **Spring Physics:** Natural damped spring (`stiffness: 120, damping: 20` on Web/CSS `cubic-bezier(0.22, 1, 0.36, 1)`; `Spring.DampingRatioNoBouncy` on Compose).
- **Perpetual Micro-Interaction:** Subtle opacity/scale pulse (`2.4s` ease-in-out) solely on the live connection indicator dot when a peer is connected.
- **Tactile Feedback:** Buttons translate `-1px` / scale `0.98` on active press; note cards lift `1px` with border darkening to `#C8C4BA` on desktop hover.
- **Performance:** Animate strictly via native immediate-mode `egui`/`eframe` transitions on Windows and Compose `animateColorAsState` / `animateDpAsState` on Android.

---

## 7. Anti-Patterns (Strictly Forbidden)
- **NO emojis** anywhere in UI copy, icons, or empty states (use crisp 1.5px stroke SVG/vector icons only).
- **NO `Inter` font** and **NO generic serifs** (`Times New Roman`, `Georgia`).
- **NO pure black (`#000000`)** — always use Charcoal Ink (`#18181B`) or Graphite (`#3F3F46`).
- **NO AI purple, magenta, or neon blue glows** — zero `box-shadow` neon blurs, zero rainbow gradients.
- **NO generic placeholder names** ("John Doe", "Acme") or English leaks — 100% natural Turkish UI copy (`Senkron`, `Bağlı`, `Sabitlenenler`, `Yeni Not`, `Anlık Eşitlendi`, `IP ile Bağlan`, `Notlarda ara...`).
- **NO overlapping text/badges** or cluttered card footers — keep every card scannable with max 3 metadata signals.

---

## 8. Milestone 2: Ana Sayfa (Modüler Karşılama / Hub)

Senkron açılışta doğrudan not listesine atlamak yerine sakin, modüler bir **Ana Sayfa (Hub)** ile açılır; kullanıcı buradan aktif **Not Defteri** modülüne veya gelecek modüllere ve **Eşleşmiş Cihazlar** yönetimine erişir.

### Yerleşim ve Bileşen Hiyerarşisi
- **Üst Çubuk (Desktop & Mobile):**
  - Sol: `Senkron` marka logosu + yerel cihaz adı rozeti (örn. `Desktop-PC` veya `Pixel 8`).
  - Sağ: Canlı Wi-Fi / Eşleşme durumu hapı (`Bağlı · 3 ms · 1 Eşleşmiş Cihaz` veya `Wi-Fi Aranıyor...`) + ikincil `IP ile Bağlan` butonu.
- **Öne Çıkan Aktif Modül Kartı — `Not Defteri`:**
  - `Pure Paper Surface (#FFFFFF)` zemin, `1.5px` `#E4E2DC` (hover/aktifte `#C85A32` vurgu) kenarlık, `20px` / `20dp` köşe yarıçapı, hafif dokunsal gölge.
  - Üst rozet: `Sync Emerald Wash (#E7F4EE)` içinde `Aktif Modül` etiketi (`#1E7A55`).
  - Başlık (`Space Grotesk`, `20px`/`18sp` Bold): `Not Defteri`.
  - Açıklama (`Plus Jakarta Sans`, `#3F3F46`): `"Aynı Wi-Fi ağındaki cihazlarla anlık paylaşılan not kartları."`
  - Canlı istatistik şeridi (`JetBrains Mono`, `12px`/`12sp`): `"{N} Not · {P} Sabitlenen"`.
  - Birincil CTA butonu (`#C85A32` Burnt Terracotta dolgu, `#FFFFFF` metin): `Not Defterini Aç`. (Not Defteri ekranında sol üstte tek tıkla geri dönüş: `Ana Sayfa`.)
- **Diğer Aktif Modüller (`Dosya Transferi`, `Ortak Pano`, `Medya & Ekran` — artık 4/4 `Aktif Modül`):**
  - Milestone 3 ve Milestone 5 itibarıyla Ana Sayfa Hub üzerindeki dört modülün tamamı (`Not Defteri`, `Dosya Transferi`, `Ortak Pano`, `Medya & Ekran`) **`Aktif Modül`** (`#E7F4EE` / `#1E7A55`) rozetine ve doğrudan modül açma aksiyonuna sahiptir.
  - Kısa tek satır Türkçe açıklamalar:
    - **Dosya Transferi**: `"Aynı ağda kablosuz ve hızlı dosya aktarımı."`
    - **Ortak Pano**: `"Cihazlar arası anlık metin ve bağlantı panosu."`
    - **Medya & Ekran**: `"İki yönlü canlı ekran yansıtma ve uzaktan kontrol."`
  - Masaüstünde Not Defteri geniş öne çıkan kartın yanında/altında asimetrik 2 veya 3 kartlık düzenli ızgara; mobilde 1 öne çıkan kart + 2 sütunlu kompakt modül ızgarası.
- **Eşleşmiş Cihazlar Bölümü (`Eşleşmiş Cihazlar`):**
  - Güvenilir (`pair_token` kayıtlı) cihazların sade kart listesi: cihaz adı (`Pixel 8` / `Masaüstü`), platform etiketi (`Android` / `Windows`), canlı çevrimiçi/çevrimdışı noktası (`#1E7A55` veya `#71717A`), son IP ve RTT (`JetBrains Mono`), sağda ikincil hayalet buton `Eşleşmeyi Kaldır` (`#B91C1C` metin, hover `#FEE2E2` dolgu).
  - Eşleşmiş cihaz yoksa sakin boş durum mesajı: `"Henüz eşleşmiş cihaz yok. İlk bağlantıda 3 sayılı güvenlik onayı istenecektir."`

---

## 9. Milestone 2: Google Tarzı 3 Sayılı Eşleşme Onayı Modalı

İlk kez bağlanan (güvenilir `pair_token` içermeyen) her iki cihaz arasında LAN üzerinden 3 dakikalık (`180 saniye`) tek seferlik **2 basamaklı sayı doğrulama** akışı gösterilir.

### Desktop Görünümü (Hedef Sayı Ekranı)
- **Modal Yüzey:** `Pure Paper Surface (#FFFFFF)`, `20px` köşe yarıçapı, `1px` `#E4E2DC` kenarlık, odaklanmış karartılmış arka plan (`rgba(24, 24, 27, 0.36)`).
- **Başlık & Gelen Cihaz:** `"Bağlantı İsteği"` (`Space Grotesk` `18px` SemiBold) ve gelen cihaz kartı (`"Pixel 8 · Android · 192.168.1.45"`).
- **Açıklama:** `"Bu cihazla eşleşmek için telefon ekranınızda aşağıdaki sayıyı seçin:"` (`#3F3F46`).
- **Merkezi Hedef Sayı Kutusu:** `Recessed Stone (#EFECE5)` veya `Terracotta Wash (#F9EBE5)` yüzey üzerinde `1.5px` `#C85A32` kenarlıklı büyük kare/dikdörtgen rozet; ortada **`JetBrains Mono` `56px` Bold, `#18181B`, `tabular-nums`** tek **2 basamaklı sayı** (örn. `64`).
- **Canlı 03:00 Geri Sayım:** `4px` yüksekliğinde `#E4E2DC` ray üzerinde `#C85A32` dolgu ilerleme çubuğu + sağında `JetBrains Mono` `12px` kalan süre sayacı (`02:48` / `03:00`).
- **Alt Eylem:** Tek ikincil/tehlike butonu: `İptal Et` (`#EFECE5` dolgu veya `#E4E2DC` kenarlık, hover `#FEE2E2` / `#B91C1C`).

### Mobile Görünümü (3 Sayılı Seçim Modalı / Bottom Sheet)
- **Modal / Sheet Yüzeyi:** `Pure Paper Surface (#FFFFFF)`, üst köşeler `24dp`, `1px` `#E4E2DC` kenarlık, odaklanmış karartma (`rgba(24, 24, 27, 0.40)`).
- **Başlık & Yönlendirme:** `"Güvenli Eşleşme"` (`Space Grotesk` `18sp` Bold), gelen masaüstü cihaz adı (`"Desktop-PC · Windows"`), alt metin `"Bilgisayar ekranındaki sayıyı seçin"` (`#3F3F46`, `14sp`).
- **3 Büyük Dokunulabilir Sayı Butonu (`>= 56dp` yükseklik, önerilen `64dp`–`72dp`):**
  - Eşit genişlikli 3 yatay kart (`Arrangement.spacedBy(12.dp)`), her biri `Pure Paper (#FFFFFF)` veya `#FAF9F6` zemin, `1.5px` `#C8C4BA` kenarlık, `16dp` radius.
  - İçinde **`JetBrains Mono` `28sp` Bold `#18181B`** 2 basamaklı sayılar (örn. `27`, `64`, `83`).
  - Dokunma/seçili durumda `#F9EBE5` dolgu + `2px` `#C85A32` kenarlık; yanlış seçimde kısa `#FEE2E2` / `#B91C1C` geri bildirimi (`"Sayı eşleşmedi"`).
- **Canlı 03:00 Geri Sayım:** `4dp` yüksekliğinde ilerleme çubuğu (`#C85A32` dolgu, `#E4E2DC` zemin) + `JetBrains Mono` `12sp` kalan süre (`"Kalan süre: 02:48"`).
- **Alt Eylem:** Tam genişlikli `48dp` yüksekliğinde `İptal Et` outlined butonu.

---

## 10. Milestone 3: Dosya Transferi Modülü (`Dosya Transferi`)

Yüksek hızlı, doğrudan ikili WebSocket akışlı (`256 KiB` parçalar, SHA-256 doğrulamalı) yerel ağ dosya paylaşım arayüzü; `Not Defteri` ile aynı Warm Paper & Charcoal Ink stüdyo estetiğini korur.

### Desktop & Mobile Yerleşim ve Bileşenler
- **Üst Çubuk:** Sol tarafta tek tıkla Ana Sayfaya dönüş butonu (`<- Ana Sayfa`) + modül başlığı (`Dosya Transferi`); sağ tarafta canlı Wi-Fi durum hapı (`Bağlı · 3 ms`) ve gelen dosyalar için `"Otomatik Kabul"` anahtarı (`#C85A32` aktif iz).
- **Gönderim / Sürükle-Bırak Alanı (`Dropzone`):**
  - `Pure Paper Surface (#FFFFFF)` zemin, `1.5px` kesik çizgili `#C8C4BA` kenarlık (dosya sürüklenirken `#C85A32` kenarlık ve `#F9EBE5` yumuşak vurgu dolgu), `16px` / `16dp` köşe yarıçapı.
  - Başlık: `"Aynı ağdaki cihazlara anında dosya gönderin"` (`Space Grotesk`), alt metin `"Dosyaları buraya bırakın veya seçin — maksimum hız, bulut yok"`.
  - Birincil CTA (`#C85A32`, `#FFFFFF` metin): `"Dosya Seç ve Gönder"`.
- **Aktif Transfer Kartları (`Aktif Transferler`):**
  - Her transfer `Pure Paper (#FFFFFF)` kart içinde (`1px` `#E4E2DC` kenarlık, `16px` radius):
    - Sol: Dosya türü vektör ikonu, dosya adı (`Space Grotesk` `15px` SemiBold), dosya boyutu (`JetBrains Mono`, örn. `24,8 MB`) ve yön/cihaz etiketi (`Pixel 8 -> Bu Cihaz` veya `Bu Cihaz -> Pixel 8`).
    - Sağ: Canlı hız ve yüzde telemetrisi (`JetBrains Mono` `tabular-nums`, örn. `42,6 MB/sn · %68`).
    - İlerleme Çubuğu: `6px` yüksekliğinde `#EFECE5` ray üzerinde `#C85A32` dolgu (`0..100%`).
    - Gelen onay bekleyen dosya için inline aksiyonlar: Birincil `"Kabul Et"` (`#1E7A55` veya `#C85A32`) ve ikincil `"Reddet"` (`#EFECE5` / `#B91C1C`); aktif transferde `"İptal Et"`.
- **Tamamlanan Transfer Geçmişi (`Tamamlananlar`):**
  - Doğrulanmış SHA-256 rozeti (`#E7F4EE` içinde `#1E7A55` `"Doğrulandı"`), saat (`JetBrains Mono`), sağda tek tık **`"Klasörü Aç"`** (Desktop) / **`"Aç"`** (Android) ikincil butonu.
  - Kayıt klasörü: Windows `%USERPROFILE%\Downloads\Senkron\`, Android `Downloads/Senkron`.

---

## 11. Milestone 3: Ortak Pano Modülü (`Ortak Pano`)

Cihazlar arası anlık metin ve bağlantı (`text` / `url`) paylaşımı için son 30 öğeyi kalıcı tutan (`clipboard.json`), döngü korumalı ortak pano ekranı.

### Desktop & Mobile Yerleşim ve Bileşenler
- **Üst Çubuk:** Sol tarafta `<- Ana Sayfa` geri dönüşü + `Ortak Pano` başlığı; sağ tarafta canlı Wi-Fi durum hapı + **`"Otomatik Pano Senkronu"`** anahtarı.
- **Hızlı Gönderim Kutusu:**
  - `Pure Paper (#FFFFFF)` kart içinde `1px` `#E4E2DC` kenarlık, `16px` radius; çok satırlı sade metin alanı (`"Metin veya bağlantı yapıştırın..."`), sağ altta birincil **`"Panoyu Gönder"`** (`#C85A32`) ve ikincil `"Sistem Panosunu Yapıştır"` butonu.
- **Pano Geçmişi Listesi (`Son Pano Öğeleri`):**
  - En fazla son 30 öğe (sabitlenenler üstte veya korunmuş).
  - Her pano kartı (`#FFFFFF` veya sabitlenmişse `#FBF6EC` Sand Paper tint, `1px` `#E4E2DC` kenarlık, `14px` radius):
    - Üst satır: Tür rozeti (`Metin` için `#EFECE5`/`#3F3F46`, `Bağlantı` için `#EEF2F6`/`#18181B`), kaynak cihaz (`Pixel 8` / `Desktop-PC`), saat (`JetBrains Mono` `14:38`).
    - İçerik: `Plus Jakarta Sans` `14px` (URL'ler için `JetBrains Mono` kırılımlı görünüm, max 3-4 satır önizleme).
    - Aksiyonlar: Tek tık **`"Kopyala"`** (`#C85A32` veya `#18181B` kompakt hap), **`"Sabitle"`** pin ikonu, **`"Sil"`** (`#B91C1C` hover `#FEE2E2`). Kopyalandığında kısa `"Kopyalandı"` `#1E7A55` geri bildirimi.

---

## 12. Milestone 3: Uygulama İkonu (`assets/icon/senkron.svg`)

Tüm platformlarda tekil, tanınabilir görsel kimlik için kaynak vektör dosya `assets/icon/senkron.svg` (`viewBox="0 0 108 108"`, `1024x1024`) kullanılır.

- **Geometrik Kompozisyon:** Kömür mürekkebi (`#18181B`) yuvarlatılmış kare zemin üzerinde, birbirine kenetlenen iki dokunsal not/dosya kartı (**Warm Paper `#F7F6F2`** arka kart + **Burnt Terracotta `#C85A32`** ön kart) ve ön kart içinde çift yönlü beyaz (`#FFFFFF` / `#FBF6EC`) senkron ok motifi.
- **Safe-Zone & Boyut Kuralları:**
  - Tüm ön plan geometrisi `108x108` tuvalin merkezindeki `66x66` (`x: 21..87`, `y: 21..87`) Android Adaptive güvenli alanı içinde (`x: 26..82`, `y: 25..83`) yer alır; `16x16` pikselde dahi okunaklı olması için minimum çizgi kalınlığı `3.5`–`4` birimdir.
  - **Windows (`.ico` + `ViewportBuilder::with_icon`):** `assets/icon/senkron.svg` esas alınarak `16x16`, `32x32`, `48x48` ve `256x256` RGBA katmanlı `desktop/assets/senkron.ico` üretilir ve `winres` ile gömülür.
  - **Android Adaptive Vector:** `res/drawable/ic_launcher_background.xml` düz `#18181B`, `res/drawable/ic_launcher_foreground.xml` ise `viewportWidth="108"` `viewportHeight="108"` ile `senkron.svg`'deki ön plan kart ve çift yönlü senkron path'lerini birebir taşır.

---

## 13. Milestone 5: Medya & Ekran Modülü (`Medya & Ekran`)

İki yönlü canlı LAN ekran yansıtma (`SKSC` ikili JPEG akışı, `~15–18 FPS`) ve uzaktan dokunma/fare/klavye kontrolü (`remote_input`) modülü; mevcut `#F7F6F2` Warm Paper, `#FFFFFF` Pure Paper, `#18181B` Charcoal Ink ve `#C85A32` Burnt Terracotta stüdyo estetiğini korur. Ana Sayfa Hub'daki 4. modül artık **`Aktif Modül`** (`#E7F4EE` / `#1E7A55`) durumundadır.

### Desktop Görünümü (`media_desktop`)
- **Üst Çubuk:**
  - Sol: `<- Ana Sayfa` geri dönüş butonu + `Medya & Ekran` başlığı.
  - Orta: İki parçalı mod seçici (`#EFECE5` kap içinde aktif sekme `#18181B` Charcoal Ink dolgu & `#FFFFFF` metin): **`"Telefonu İzle & Yönet"`** ve **`"PC Ekranını Paylaş"`**.
  - Sağ: Canlı Wi-Fi durum hapı (`"Bağlı · 3 ms · 192.168.1.110:45872"`) ve bağlı cihaz rozeti (`"Pixel 8 · Çevrimiçi"`).
- **Sol / Orta Canlı Ekran Tuvali:**
  - Üst telemetri şeridinde canlı yeşil nokta (`#1E7A55`) + `JetBrains Mono` `tabular-nums` telemetri hapı: **`"18 FPS · 12 ms · 720x1600"`** (`#E7F4EE` zemin, `#1E7A55` metin).
  - **#18181B Charcoal Ink** yansıtma çerçevesi (`16px` köşe yarıçapı, `1px` `#E4E2DC` dış çerçeve) içinde tam en-boy oranı korunmuş canlı telefon veya PC ekran görüntüsü (üstüne binen yazı yok).
  - Tıklama ve sürükleme koordinatları çerçeve içindeki gerçek görüntü dikdörtgenine göre `0.0..1.0` normalize edilir.
- **Sağ Kontrol & Uzaktan Girdi Rayı (`320px`–`360px`):**
  - **Oturum Kartı (`#FFFFFF`, `16px` radius):** Cihaz bilgisi, birincil **`"PC Ekranını Paylaş"`** / **`"Telefon Ekranını İzle"`** (`#C85A32` dolgu, `#FFFFFF` metin) ve aktifken **`"Durdur"`** (`#FEE2E2` dolgu, `#B91C1C` metin) butonları.
  - **Android Gezinme Tuşları (`Cihaz Gezinme Tuşları`):** 3 eşit dokunsal buton (`#EFECE5` dolgu, `#18181B` metin, `10px` radius): **`"Geri"`**, **`"Ana Ekran"`**, **`"Son Uygulamalar"`**.
  - **Uzaktan Metin Gönderme Kartı:** Tek satır metin girişi (`"Telefona metin gönder..."`), **`"Gönder"`** (`#C85A32`) ve kompakt **`"Enter"`** / **`"Sil"`** (`#EFECE5`) tuşları.

### Mobile Görünümü (`media_mobile`)
- **Üst Çubuk & Mod Seçici:**
  - Üst satır: `<- Ana Sayfa` geri butonu + **`"Medya & Ekran"`** + canlı Wi-Fi durum hapı (`"Bağlı · 4 ms"`).
  - Hemen altında tam genişlikli segmente sekme çubuğu: **`"PC Ekranı"`** ve **`"Ekranımı Yansıt"`**.
- **Canlı PC Ekran Görüntüleyicisi (`PC Ekranı` sekmesi):**
  - Üst meta satırı: `"Desktop-PC · Windows"` ve `JetBrains Mono` telemetri hapı (`"16 FPS · 11 ms · 1280x720"`).
  - `#18181B` Charcoal çerçeve içinde en-boy oranı korunmuş canlı PC ekranı + **`"PC Ekranını Başlat"`** (`#C85A32`) / **`"Durdur"`** (`#B91C1C`) butonu.
  - Etkileşim Modu Çipleri (`>= 44dp` dokunma hedefi, yatay sıra): **`"Sol Tık"`**, **`"Sağ Tık"`**, **`"Çift Tık"`**, **`"Sürükle"`** (aktif çip `#18181B` / `#FFFFFF`, pasif `#EFECE5` / `#3F3F46`).
  - Kompakt PC Klavye Çubuğu: `"Bilgisayara metin yaz..."` + **`"Gönder"`**, **`"Enter"`**, **`"Sil"`**.
- **Telefon Ekranını Yansıt (`Ekranımı Yansıt` sekmesi / Alt CTA):**
  - Belirgin birincil **`"Telefon Ekranını Yansıt"`** (`#C85A32`, `52dp` yükseklik) ve aktifken **`"Yayını Durdur"`** (`#B91C1C`) aksiyonu; PC'den istek gelip henüz ekran paylaşım izni verilmemişse net Türkçe izin istem kartı.

---

## 14. Milestone 9: 2. Ekran Modu — Sadeleştirilmiş Yerleşim & Wi-Fi Adaptif Durum Şeridi

`render_media_second_display` ekranındaki üst üste binmiş üç kart ve yinelenen kontrol butonları kaldırılarak **3 bölgeli tek-odaklı hiyerarşiye** indirgenir. Tüm renkler (`#F7F6F2` Warm Paper, `#FFFFFF` Pure Paper, `#EFECE5` Recessed Stone, `#18181B` Charcoal Ink, `#3F3F46` Graphite Body, `#71717A` Muted Steel, `#E4E2DC` Whisper Border, `#C85A32` Burnt Terracotta, `#1E7A55`/`#E7F4EE` Sync Emerald, `#B91C1C`/`#FEE2E2` Crimson Delete) ve tipografi (`Space Grotesk`, `Plus Jakarta Sans`, `JetBrains Mono`) korunur; sıfır emoji, sıfır neon kuralı geçerlidir.

### 1. Üst Hero Çubuğu (`Pure Paper #FFFFFF`, `16px` radius, `1.2px` `#E4E2DC` kenarlık, `20px` iç boşluk)
- **Sol / Üst Satır (Durum & Aktif Kaynak Özeti):**
  - Canlı durum hapı: Yayındayken `"2. Ekran Yayında"` (`#1E7A55` / `#E7F4EE`), hazırken `"2. Ekran Hazır"` (`#1E7A55` / `#E7F4EE`), sürücü/ikinci monitör yoksa `"Pencere Modu Hazır"` (`#A16207` / `#FEF3C7`).
  - Sağda tek kompakt telemetri şeridi:
    - **Canlı Wi-Fi Adaptif Rozeti** (`JetBrains Mono` `11.5px`, `tabular-nums`, `#E7F4EE` zemin / `#1E7A55` metin; bilinmiyorsa `#EFECE5` / `#71717A`): örn. **`"5 GHz · 866 Mbps · 6 ms"`** veya **`"2.4 GHz · 72 Mbps · 14 ms"`**.
    - Aktif codec/FPS hapı (`"H.264 HW · 60 FPS"` veya `"JPEG · 30 FPS"`).
- **Orta Başlık & Aktif Kaynak Satırı:**
  - Başlık (`Space Grotesk` `20px` Bold, `#18181B`): **`"2. Ekran Modu"`**
  - Tek satır aktif kaynak özeti (`Plus Jakarta Sans` `13.5px`, `#3F3F46`): örn. `"Aktif kaynak: Ekran 2 (1920×1080)"` veya `"Aktif kaynak: Opera (1600×900)"` — kullanıcı neyi yayınlayacağını tek bakışta görür.
- **Sağ / Alt Tekil Ana Eylem:**
  - Ekran genelinde **yalnızca tek bir** ana CTA butonu bulunur (kart içinde ikinci "Başlat" butonu tekrarlanmaz):
    - Pasifken: **`"2. Ekranı Başlat"`** (`#C85A32` Burnt Terracotta dolgu, `#FFFFFF` metin, `10px` radius, `min-height: 40px`).
    - Yayındayken: **`"2. Ekranı Durdur"`** (`#FEE2E2` dolgu, `#B91C1C` metin, `10px` radius, `min-height: 40px`).

### 2. Tekli Kaynak Sekmesi + Görsel Kart Izgarası (`Pure Paper #FFFFFF`, `16px` radius, `1.2px` `#E4E2DC` kenarlık)
- **Üst Kontroller Satırı (Tek Satırda Sekmeler + Kalite Hapları):**
  - Sol: İki parçalı segmente kaynak sekmesi (`#EFECE5` kap içinde aktif sekme `#18181B` Charcoal Ink dolgu & `#FFFFFF` metin, `10px` radius):
    - **`"Monitör / 2. Ekran"`**
    - **`"Uygulama Penceresi"`**
  - Sağ: Kompakt kalite hapları (`height: 30px`, `8px` radius, aktif `#C85A32` / `#FFFFFF`, pasif `#EFECE5` / `#18181B`):
    - **`"Otomatik (Wi-Fi)"`** (varsayılan, adaptif AIMD), **`"Hızlı"`**, **`"Dengeli"`**, **`"Net"`**.
    - *(Mobil `MediaScreen.kt` PC Ekranı görünümünde de aynı `Otomatik` hapı ve canlı Wi-Fi/RTT rozeti kullanılır.)*
- **Koşullu Tek İçerik Bölgesi (Buton Duvarı Yasak — Yalnızca Seçili Sekme Gösterilir):**
  - **`"Monitör / 2. Ekran"` seçiliyken:**
    - 2 sütunlu (genişliğe göre `auto-fill` / `2` sütun) temiz **Monitör Kart Izgarası** (`gap: 12px`, kart `12px` radius, seçili kart `1.5px` `#C85A32` kenarlık & `#F9EBE5` yumuşak dolgu, pasif kart `#FAF9F6` / `#E4E2DC`): her kartta monitör adı (`Ekran 1 — Ana`, `Ekran 2`), `JetBrains Mono` çözünürlük (`1920×1080`) ve `Birincil` / `Uzatılmış` rozeti.
    - İkinci monitör henüz yoksa kart alanında tek sade yönlendirme kutusu (`#EFECE5` zemin, `"İkinci monitör algılanmadı. Sanal ekran sürücüsünü aşağıdan kurabilir veya Uygulama Penceresi sekmesine geçebilirsiniz."`).
  - **`"Uygulama Penceresi"` seçiliyken:**
    - Üst sağda kompakt **`"Listeyi Yenile"`** (`#EFECE5`) ve **`"Win+Tab Seçici"`** (`#18181B` / `#FFFFFF`) butonları.
    - Tam genişlikli kayan metin butonları yerine **2 veya 3 sütunlu temiz Pencere Kart Izgarası** (`12px` radius, `1px` `#E4E2DC` kenarlık, seçili `#C85A32` kenarlık & `#F9EBE5` dolgu): her kartta uygulama adı (`Space Grotesk` `13px` SemiBold, tek satır truncate), boyut rozeti (`JetBrains Mono` `1600×900`) ve simge durumundaysa sade `"Simge"` etiketi.

### 3. Varsayılan Kapalı `"Gelişmiş & Sürücü"` Açılır Bölümü (`Collapsible`)
- İkincil/nadir kullanılan sistem ayarları varsayılan olarak **kapalı** tek bir açılır satır altında toplanır (`#EFECE5` / `#FAF9F6` başlık şeridi, `1px` `#E4E2DC` kenarlık, `12px` radius, `SPACE_GROTESK` `13px` SemiBold):
  - Başlık: **`"> Gelişmiş & Sürücü"`** (açıkken **`"v Gelişmiş & Sürücü"`**).
- Açıldığında 3 temiz satır halinde yalnızca şunları barındırır:
  1. **Sanal Ekran Sürücüsü (`MttVDD`):** **`"Sanal Ekran Kur (MttVDD)"`**, `"Uzat Moduna Geç"`, `"Windows Ekran Ayarları"`, `"Monitörleri Yenile"`.
  2. **Monitör Çözünürlük Önayarları:** Seçili monitör için `1920×1080`, `1600×900`, `1280×720` çözünürlük butonları (`SYNC_EMERALD` aktif).
  3. **Pencere Etkileşim Seçeneği:** `"Odaklanıp Tıkla & Geri Dön (Opera/Chrome)"` onay kutusu.

---

## 15. Milestone 11: Uzaktan P2P Erişim, Bağlantı Uygunluk Testi, Canlı Ses & Sistem Servisi Arayüzü

M11 ile Senkron yerel Ev Wi-Fi sınırının dışına çıkar. Tüm arayüz aynı **Studio Editorial** renk sistemini (`Warm Paper #F7F6F2`, `Pure Paper #FFFFFF`, `Recessed Stone #EFECE5`, `Charcoal Ink #18181B`, `Burnt Terracotta #C85A32`, `Sync Emerald #1E7A55`/`#E7F4EE`, `Searching Amber #A16207`/`#FEF3C7`, `Crimson Delete #B91C1C`/`#FEE2E2`) ve tipografiyi (`Space Grotesk`, `Plus Jakarta Sans`, `JetBrains Mono`) korur. Sıfır emoji, sıfır neon.

> **Sade Türkçe UX Kuralı:** Birincil başlıklarda, butonlarda veya durum rozetlerinde **ASLA** `STUN`, `Nostr`, `NAT4`, `Hole Punching` gibi ham ağ jargonu kullanılmaz. Teknik teşhis detayı en fazla küçük, soluk gri (`#71717A`) `JetBrains Mono` `11px` alt satırda verilir.

### 1. Üst Bağlantı Yolu Rozeti (PC & Android Top Bar)
`TopBar` / `render_header` sağındaki durum rozeti (`9999px` pill, `1px` çerçeve, `8px` durum noktası, `JetBrains Mono` `12px` Medium) aktif bağlantı yolunu tek bakışta gösterir:

| Durum | Tam Metin | Arka Plan (Wash) | Kenarlık (`1px`) | Metin & Nokta Rengi |
| :--- | :--- | :--- | :--- | :--- |
| **Yerel Ev Wi-Fi Bağlı** | **`Ev Wi-Fi · 4 ms`** | `#E7F4EE` (`Sync Emerald Wash`) | `#1E7A55` (`%25`) | `#1E7A55` (`Sync Emerald`) |
| **Uzaktan P2P Bağlı** | **`Uzaktan P2P · 32 ms`** | `#F9EBE5` (`Terracotta Wash`) | `#C85A32` (`%30`) | `#C85A32` (`Burnt Terracotta`) |
| **Cihaz Aranıyor / Bağlanıyor** | **`PC Aranıyor...`** | `#FEF3C7` (`Searching Amber Wash`) | `#A16207` (`%25`) | `#A16207` (`Searching Amber`) |

*(Not: Gecikme değeri canlı RTT ms ile güncellenir, örn. `Ev Wi-Fi · 3 ms` veya `Uzaktan P2P · 38 ms`.)*

### 2. Mobil `"Uzaktan Bağlan"` Akışı (`HomeScreen.kt`)
Ev Wi-Fi ağı dışında olunduğunda veya yerel LAN bağlantısı kurulamadığında eşleşmiş PC kartının (`PairedDeviceCard`) yanında/altında doğrudan aksiyon açılır:
- **Kart yüzeyi:** `#FFFFFF`, `1px solid #E4E2DC`, `16px` radius, `16dp` iç boşluk (`Elevated/Card` düzeni).
- **Kısa rehber metin (1 satır):** `Plus Jakarta Sans` `13px`, `#71717A` (`Muted Steel`):
  - **`"Farklı ağdasınız — evdeki PC'ye şifreli doğrudan bağlanın"`**
- **Tek tık birincil buton:** `#C85A32` (`Burnt Terracotta`) dolgu, `#FFFFFF` metin, `10px` radius, `Space Grotesk` `13px` SemiBold:
  - Etiket: **`"Uzaktan Bağlan"`** (bağlantı kurulurken **`"Bağlanıyor..."`**, bağlıyken rozet `Uzaktan P2P · XX ms` olur ve ikincil **`"Bağlantıyı Kes"`** `#EFECE5` / `#18181B` aksiyonuna döner).

### 3. Masaüstü Uzaktan Erişim Anahtarı (PC Ana Sayfa / Üst Çubuk)
PC tarafında kullanıcının ev dışından erişimi tek tıkla açıp kapatabilmesi için PC Ana Sayfa (`Home`) eşleşme/durum kartında ve `Medya & Ekran` üst şeridinde belirgin tek bir anahtar bulunur:
- **Etiket (`Space Grotesk` `14px` SemiBold, `#18181B`):** **`"Uzaktan Erişime İzin Ver"`**
- **Alt açıklama (`Plus Jakarta Sans` `12px`, `#71717A`):** `"Ev dışındayken eşleşmiş telefonunuzdan bu bilgisayara şifreli P2P erişimi açar"`
- **Switch görseli:** Kapalıyken `#E4E2DC` kanal + `#71717A` düğme; açıkken `#1E7A55` (`Sync Emerald`) kanal + `#FFFFFF` düğme. Açıkken sağında küçük `JetBrains Mono` `11px` `#1E7A55` durum etiketi (`"Hazır"` / `"Aktif"`).

### 4. Tek Tık `"Bağlantı Uygunluğunu Test Et"` Kartı (PC & Android)
Kullanıcının kendi ağı üzerinden doğrudan P2P bağlantı kurup kuramayacağını önceden doğrulaması için Ana Sayfa / Ağ Ayarları bölümünde kompakt test kartı yer alır:
- **Kart yüzeyi:** `#FAF9F6` (`Muted Card`), `1px solid #E4E2DC`, `14px` radius, `16px` padding.
- **Başlık (`Space Grotesk` `14px` SemiBold, `#18181B`):** **`"Bağlantı Uygunluğu"`**
- **Tetikleyici buton:** **`"Bağlantı Uygunluğunu Test Et"`** (`#EFECE5` zemin, `1px solid #E4E2DC`, `#18181B` metin, hover `#E4E2DC`, `10px` radius; test sürerken **`"Test Ediliyor..."`** + `#A16207` wash).
- **3 Net Sonuç Durumu (`12px` radius iç sonuç şeridi, `12px` padding):**
  1. **Yeşil (`#E7F4EE` zemin, `1px solid #1E7A55` `%25`, `#1E7A55` başlık):**
     - Başlık: **`"Doğrudan Bağlantıya Uygun"`**
     - Alt metin (`#3F3F46`): `"Aracısız hızlı uzaktan erişim hazır"`
  2. **Sarı / Amber (`#FEF3C7` zemin, `1px solid #A16207` `%25`, `#A16207` başlık):**
     - Başlık: **`"Kısıtlı Ağ"`**
     - Alt metin (`#3F3F46`): `"Karşı cihaz uygunsa çalışır"`
  3. **Kırmızı (`#FEE2E2` zemin, `1px solid #B91C1C` `%25`, `#B91C1C` başlık):**
     - Başlık: **`"Engelli / İnternet Yok"`**
     - Alt metin (`#3F3F46`): `"Ağ erişimi veya doğrudan bağlantı desteklenmiyor"`
- **Opsiyonel teknik alt satır:** Sonuç şeridinin altında en fazla 1 küçük `JetBrains Mono` `11px` `#71717A` satır (örn. `NAT tipi: Konik · Gecikme: 18 ms`) yer alabilir; asla ana başlık yerine geçmez.

### 5. Canlı Ses Kontrolü (`MediaScreen.kt` & PC Ekran Paylaşımı UI)
İzle / 2. Ekran modunda bilgisayar sesini telefona akıtmak ve tek tıkla susturmak için üst/yüzen araç çubuğuna (`SecondDisplayReceiverOverlay` & `FullscreenPcViewer` & PC kontrol şeridi) tek buton eklenir:
- **Buton etiketi:** **`"Ses Aç / Kapat"`** (veya kısa araç çubuğunda aktif durum metniyle **`"Ses Açık"`** / **`"Ses Kapalı"`**; erişilebilirlik etiketi daima `"Ses Aç / Kapat"`).
- **Renk durumları (`9999px` pill veya `10px` radius kompakt buton, `36px` yükseklik):**
  - **Açık (Canlı Ses Aktif):** `#E7F4EE` (`Sync Emerald Wash`) zemin, `1px solid #1E7A55` (`%35`), `#1E7A55` (`Sync Emerald`) metin ve `8px` canlı durum noktası.
  - **Kapalı (Sessiz):** `#EFECE5` (`Recessed Stone`) zemin, `1px solid #E4E2DC`, `#3F3F46` (`Graphite Body`) metin.

### 6. Aşama 2 — PC Sistem Servisi Kartı (Gelişmiş / Ayarlar)
Windows UAC istemleri ve Kilit Ekranı arkasında kesintisiz ekran yakalama/giriş desteği için PC `Gelişmiş & Sürücü` / `Ayarlar` bölümünde Sistem Servisi kontrol kartı yer alır:
- **Kart yüzeyi:** `#FFFFFF`, `1px solid #E4E2DC`, `14px` radius, `16px` padding.
- **Başlık (`Space Grotesk` `14px` SemiBold, `#18181B`):** **`"Sistem Servisi (UAC & Kilit Ekranı)"`**
- **Alt açıklama (`Plus Jakarta Sans` `12px`, `#71717A`):** `"Yönetici onay pencereleri ve kilit ekranında kontrolü korur"`
- **Canlı durum rozeti (`9999px` pill, `JetBrains Mono` `11px`):**
  - Aktifken: **`"Kurulu ve Çalışıyor"`** (`#E7F4EE` zemin, `#1E7A55` metin)
  - Kurulu değilken: **`"Kurulu Değil"`** (`#EFECE5` zemin, `#71717A` metin)
- **Tek tık aksiyon butonları (yalnızca ilgili durumdaki buton öne çıkar):**
  - Kurulu değilken: **`"Servisi Kur"`** (`#C85A32` Burnt Terracotta dolgu, `#FFFFFF` metin, `10px` radius).
  - Kuruluyken: **`"Servisi Kaldır"`** (`#FEE2E2` Crimson Wash zemin, `1px solid #B91C1C` `%30`, `#B91C1C` metin, `10px` radius).

---

## 16. Milestone 12: Tek Bakışta Çoklu Bağlantı (USB · Ev Wi-Fi · Uzaktan P2P · Bluetooth) Arayüzü

Tüm bağlantı yolları (Kablolu USB, Ev Wi-Fi, Uzaktan P2P, Bluetooth) mevcut **Calm Tactile Studio Notebook** estetiğini bozmadan tek bakışta taranabilir şekilde birleştirilir; nadir kullanılan sistem/teşhis ayarları varsayılan kapalı `Gelişmiş` çekmecesine alınarak Ana Sayfa'nın dikey şişmesi önlenir.

> **Sade Türkçe & Görsel Disiplin Kuralı:** Sıfır emoji, sıfır neon, sıfır saf siyah (`#000000`). Birincil başlıklarda, butonlarda veya durum rozetlerinde **`RNDIS`, `CDC-NCM`, `RFCOMM`, `SPP`, `UUID`, `Smartsocket`, `STUN`, `Nostr`, `MAC`** ham jargonu **YASAKTIR** (teknik teşhis detayı en fazla `Gelişmiş` içinde `JetBrains Mono` `11px` `#71717A` alt satırda verilir).

### 16.1 Yeni Ortak Renk Tokenları (`desktop/src/ui.rs` & `Theme.kt` `SenkronColors`)
Mevcut palet (`WarmPaper #F7F6F2`, `PurePaper #FFFFFF`, `MutedCard #FAF9F6`, `RecessedStone #EFECE5`, `CharcoalInk #18181B`, `GraphiteBody #3F3F46`, `MutedSteel #71717A`, `WhisperBorder #E4E2DC`, `FocusedStoneBorder #C8C4BA`, `BurntTerracotta #C85A32`, `TerracottaWash #F9EBE5`, `SyncEmerald #1E7A55`, `SyncEmeraldWash #E7F4EE`, `SearchingAmber #A16207`, `SearchingAmberWash #FEF3C7`, `CrimsonDelete #B91C1C`, `CrimsonWash #FEE2E2`) korunur; Bluetooth için mevcut `Slate` kağıt dokusuyla uyumlu 3 sabit eklenir:

| Token Adı | Hex / Değer | Kullanım |
| :--- | :--- | :--- |
| **`SLATE_WASH` / `SlateWash`** | `#EEF2F6` | Bluetooth durum hapı, Bluetooth ikincil CTA ve Medya koruma şeridi zemini |
| **`SLATE_INK` / `SlateInk`** | `#2B4C7E` | Bluetooth metin, ikon ve durum noktası (`#EEF2F6` üzerinde WCAG AAA `7.8:1`) |
| **`SLATE_BORDER` / `SlateBorder`** | `rgba(43, 76, 126, 0.25)` | Bluetooth hapı, butonu ve koruma şeridi `1px` kenarlığı |

### 16.2 Birleşik Üst Bağlantı Durumu Hapı (Desktop `render_header` & Android `ConnectionPathStatusPill`)
- **Öncelik Sırası (`transport_rank` / `ConnectionPath.priority`):** `USB (4)` > `Ev Wi-Fi (3)` > `Uzaktan P2P (2)` > `Bluetooth (1)` > `Aranıyor (0)`. Her zaman en yüksek öncelikli aktif güvenilir oturum gösterilir.
- **Geometri & Tipografi:** `9999px`/`9999dp` pill, `1px`/`1dp` kenarlık, iç boşluk Desktop `12px 6px` / Android `10dp 7dp`, `8px`/`8dp` durum noktası (bağlıyken `2.4s` yumuşak nefes alma opazitesi `0.4–1.0`), metin Desktop `JetBrains Mono 12px Medium` / Android `JetBrains Mono 11.5sp Medium` (aranırken `Plus Jakarta Sans`).

| Öncelik | Durum | Tam Türkçe Metin | Dolgu (Wash) | Kenarlık (`1px`/`1dp`) | Metin Rengi | Nokta Rengi |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **4** | **USB Kablolu** | `USB Kablolu · {rtt} ms` *(RTT yoksa `USB Kablolu`)* | `#EFECE5` (`RecessedStone`) | `#C8C4BA` (`FocusedStoneBorder`) | `#18181B` (`CharcoalInk`) | `#1E7A55` (`SyncEmerald`) |
| **3** | **Ev Wi-Fi** | `Ev Wi-Fi · {rtt} ms` *(RTT yoksa `Ev Wi-Fi`)* | `#E7F4EE` (`SyncEmeraldWash`) | `#1E7A55` (`%25`) | `#1E7A55` (`SyncEmerald`) | `#1E7A55` (`SyncEmerald`) |
| **2** | **Uzaktan P2P** | `Uzaktan P2P · {rtt} ms` *(RTT yoksa `Uzaktan P2P`)* | `#F9EBE5` (`TerracottaWash`) | `#C85A32` (`%30`) | `#C85A32` (`BurntTerracotta`) | `#C85A32` (`BurntTerracotta`) |
| **1** | **Bluetooth** | `Bluetooth · {rtt} ms` *(RTT yoksa `Bluetooth`)* | `#EEF2F6` (`SlateWash`) | `#2B4C7E` (`%25`) | `#2B4C7E` (`SlateInk`) | `#2B4C7E` (`SlateInk`) |
| **0** | **Aranıyor** | `PC Aranıyor...` *(Ara durumlar: `Uzaktan Bağlanıyor...`, `Bluetooth Bağlanıyor...`, `Onay Bekliyor...`)* | `#FEF3C7` (`SearchingAmberWash`) *(BT bağlanırken `#EEF2F6`)* | `#A16207` (`%25`) *(BT: `#2B4C7E` `%25`)* | `#A16207` (`SearchingAmber`) *(BT: `#2B4C7E`)* | `#A16207` *(BT: `#2B4C7E`)* |

### 16.3 Desktop Yerleşimi (`desktop/src/ui.rs`) — Tek Bakışta `~652px` Bütçe

#### A. Üst Çubuk (`render_header`, `60px` sabit)
- Sol: `[<- Ana Sayfa]` (alt sayfalarda) + `30px` Logo + Sayfa Başlığı (`Space Grotesk 20px Bold`) + `Cihaz · :45872` mono çipi (`header_w >= 820px`) + **Birleşik Durum Hapı (§16.2)**.
- Sağ: `IP ile Bağlan` (`36px` h, `#EFECE5`) + alt sayfa aksiyonları.

#### B. Ana Sayfa (`render_home`, `Margin::symmetric(24.0, 18.0)`, `max_width: 1260px`)
Sağ sütundaki 3 kartlık dikey yığılma kaldırılır; Ana Sayfa **3 dengeli yatay banda** ayrılır (`Gelişmiş` kapalıyken toplam yükseklik `~652px` — `1280×720` ekranda dahi 4 modülün tamamı kaydırmasız görünür):

1. **Kompakt Başlık Satırı (`34px`):** Sol `Senkron Çalışma Alanı` (`Space Grotesk 22px Bold #18181B`), sağda `JetBrains Mono 11px #71717A` yerel adres (`192.168.1.110:45872`).
2. **Band 1 — Kompakt `"Bağlantı Kanalları"` Şeridi (`~88px`, `PurePaper #FFFFFF`, `1px #E4E2DC`, `16px` radius, `Margin::symmetric(18.0, 14.0)`):**
   - **Satır 1 (Canlı Kanal Durum Çipleri, `item_spacing.x = 8px`):**
     - Sol etiket: `BAĞLANTI KANALLARI` (`Space Grotesk 11px Bold uppercase #71717A`).
     - 4 kompakt canlı durum çipi (`28px` h, `9999px` pill, `6px` nokta, `JetBrains Mono 11.5px Medium`):
       1. **USB:** Aktif `USB · {rtt} ms` (`#EFECE5`/`#18181B`, nokta `#1E7A55`) · Kablo algılandı `USB · Hazır` (`#FEF3C7`/`#A16207`) · Pasif `USB · Bağlı Değil` (`#FAF9F6`/`#71717A`). Hover ipucu: `"Kablo takıp telefonda USB Paylaşımını açın — otomatik geçer."`
       2. **Wi-Fi:** Aktif `Wi-Fi · {rtt} ms` (`#E7F4EE`/`#1E7A55`) · Dinlemede `Wi-Fi · Hazır` (`#EFECE5`/`#3F3F46`).
       3. **P2P:** Aktif `P2P · {rtt} ms` (`#F9EBE5`/`#C85A32`) · Açık `P2P · Hazır` (`#E7F4EE`/`#1E7A55`) · Kapalı `P2P · Kapalı` (`#FAF9F6`/`#71717A`).
       4. **Bluetooth:** Aktif `Bluetooth · {rtt} ms` (`#EEF2F6`/`#2B4C7E`) · Açık `Bluetooth · Hazır` (`#EEF2F6`/`#2B4C7E`) · Adaptör yok `Bluetooth · Yok` (`#FAF9F6`/`#71717A`) · Kapalı `Bluetooth · Kapalı` (`#FAF9F6`/`#71717A`).
     - Sağda ağda keşfedilmiş ama bağlanmamış cihaz varsa kompakt `#F9EBE5`/`#C85A32` buton: `"{N} Yeni Cihaz"` (tıklayınca `connect_modal_open = true`).
   - **İnce Ayırıcı (`1px #E4E2DC`, üst/alt `8px` boşluk)**
   - **Satır 2 (Hızlı Kanal Anahtarları + `Gelişmiş` Çekmece Tetikleyici):**
     - Sol (`gap: 20px`):
       - **`Uzaktan Erişim`** (`Plus Jakarta Sans 12.5px SemiBold #18181B`) + `emerald_switch` (`36×20px`, tooltip: `"Ev dışındayken eşleşmiş telefonunuzdan şifreli doğrudan erişimi açar"`).
       - **`Bluetooth`** (`Plus Jakarta Sans 12.5px SemiBold #18181B`) + `emerald_switch` (adaptör yoksa switch pasif + sağında `#71717A` `11.5px`: `"Bluetooth adaptörü algılanmadı"`).
     - Sağ: Tek açılır çekmece butonu **`"> Gelişmiş"`** (açıkken **`"v Gelişmiş"`**, `#EFECE5`, `1px #E4E2DC`, `8px` radius, `30px` h, `12px` SemiBold `#18181B`).
   - **Açılır `Gelişmiş` Çekmecesi (Varsayılan KAPALI; açıldığında şeridin `8px` altında `#FAF9F6`, `1px #E4E2DC`, `14px` radius, `16px` padding, geniş ekranda 2×2 ızgara `gap: 12px`):**
     1. **Otomatik USB Köprüsü (ADB):** Başlık **`"Otomatik USB Köprüsü"`** (`13.5px` Bold) + `emerald_switch` + durum hapı (`"Aktif"` `#E7F4EE`/`#1E7A55` veya `"Beklemede"` `#EFECE5`/`#71717A`) + açıklama `"USB Hata Ayıklama açık cihazlarda kablo takılınca sıfır tıkla otomatik bağlanır"` + teknik mono alt satır (`11px` `#71717A`): `"Yerel ADB tüneli · 127.0.0.1:45872"`.
     2. **Bağlantı Uygunluğu Testi:** §15.4 bloğu (`"Bağlantı Uygunluğu"`, `"Bağlantı Uygunluğunu Test Et"` / `"Test Ediliyor..."`, 3 renkli sonuç şeridi + `11px` mono `nat_label` alt satırı).
     3. **Sistem Servisi (UAC & Kilit Ekranı):** §15.6 bloğu (`"Sistem Servisi (UAC & Kilit Ekranı)"`, durum hapı, `"Servisi Kur"` / `"Servisi Kaldır"` + `"Durumu Yenile"`).
     4. **Akıcı Ekran Sınırı:** Onay kutusu **`"Ekran Sınırı Takılmasını Kaldır (Akıcı Pencere Taşıma)"`** + 1 satır açıklama `"2. Ekran açıkken Windows kenar yapışmasını otomatik kaldırır"` + ikincil link `"Sanal Ekran Sürücüsü -> Medya & Ekran"`.
3. **Band 2 — Dengeli Üst Kart Satırı (`gap: 16px`, geniş ekranda `60% / 40%`, ikisi de `~200px` yüksekliğinde):**
   - Sol (`60%`): **`Not Defteri`** öne çıkan kartı (`20px` radius, `20px` padding, `Aktif Modül` + `Anlık Eşitlendi`, `20px` başlık, `{N} Not · {P} Sabitlenen` + `#C85A32` `"Not Defterini Aç"`).
   - Sağ (`40%`): **`Eşleşmiş Cihazlar`** kartı (yalnız bu kart, `16px` radius, `16px` padding). Her cihaz satırında aktif kanala göre renklenen `8px` nokta + cihaz adı + sağda aktif kanal/RTT (`USB · 1 ms` / `Ev Wi-Fi · 4 ms` / `Uzaktan P2P · 32 ms` / `Bluetooth · 14 ms` / `Çevrimdışı`), alt satırda `Android · {last_ip}` + kompakt `"Eşleşmeyi Kaldır"`.
4. **Band 3 — `MODÜLLER` (`12px` Bold `#71717A`) + 3 Eşit Sütun (`gap: 16px`, `min_height: 148px`):**
   - **`Dosya Transferi`** | **`Ortak Pano`** | **`Medya & Ekran`** *(Bluetooth bağlıyken Medya kartı telemetrisi `#2B4C7E` tonla `"Bluetooth · Önizleme"` gösterir).*
   - *(Dar pencere `< 860px`: `Bağlantı Kanalları` satırları `horizontal_wrapped` ile sarılır; Band 2 + Band 3 mevcut 2/1 sütun kırılımlarını korur.)*

#### C. Desktop `Medya & Ekran` (`render_media` & alt sekmeler)
- Eski yinelenen `"Uzaktan Erişime İzin Ver"` şeridi kaldırılır; üstte tek `40px` telemetri & ses şeridi kalır: Sol = aktif bağlantı telemetri hapı (`USB Kablolu · 480 Mbps · 1 ms` / `5 GHz · 866 Mbps · 4 ms` / `Bluetooth · Önizleme`), Sağ = `Ses Aç / Kapat` butonu.
- **Bluetooth Aktifken Sakin Bilgi Şeridi (`#EEF2F6` Slate Wash, `1px solid rgba(43, 76, 126, 0.25)`, `12px` radius, `12px 16px` padding):**
  - Sol: `8px` `#2B4C7E` nokta + Başlık **`"Bluetooth Bağlantısı Aktif"`** (`Space Grotesk 13px Bold #2B4C7E`) + gövde (`Plus Jakarta Sans 12.5px #3F3F46`):
    - *Telefonu İzle / PC Paylaş sekmeleri:* `"Yüksek hızlı ekran ve canlı ses için Ev Wi-Fi veya USB önerilir. İsterseniz düşük hızlı önizleme (640p · 5–8 FPS) başlatabilirsiniz."`
    - *2. Ekran sekmesi:* `"2. Ekran modu ve canlı ses aktarımı için Ev Wi-Fi veya USB bağlantısı gereklidir. Fare, klavye ve dosya paylaşımı Bluetooth üzerinden kesintisiz çalışır."`
  - Sağ aksiyon (*Telefonu İzle / PC Paylaş*): Kompakt seçenek butonu **`"Düşük Hızlı Önizleme"`** (pasif `#FFFFFF`, `1px #2B4C7E` `%35`, `#2B4C7E` metin; aktif `#2B4C7E` dolgu, `#FFFFFF` metin, `8px` radius, `32px` h).
  - **Guardrail Durumları (BT aktifken):**
    - `Ses Aç / Kapat` -> pasif (`#EFECE5` dolgu, `#71717A` metin), etiket **`"Ses (Wi-Fi / USB Gerekli)"`**.
    - `2. Ekranı Başlat` -> pasif (`#EFECE5`, `#71717A`, `1px #E4E2DC`), altında `12px #2B4C7E`: `"Ev Wi-Fi veya USB bağlandığında otomatik etkinleşir."`
    - `Telefon Ekranını İzle` / `PC Ekranını Paylaş` -> BT'de etiket **`"Düşük Hızlı Önizleme Başlat"`** (`#2B4C7E` dolgu, `#FFFFFF` metin) ve kalite seçici kilitli rozet gösterir (`"640p · 5–8 FPS · Bluetooth"`).

### 16.4 Android Yerleşimi (`HomeScreen.kt`, `SenkronScreen.kt`, `MediaScreen.kt`, `FilesScreen.kt`, `Theme.kt`)

#### A. Üst Çubuk (`HomeTopBar`, `ModuleSubTopBar`, `NotesModuleTopBar`)
- `HomeTopBar`: Sol = `26dp` Logo + `Senkron` (`20sp` Bold) / `deviceName` (`11sp` `#71717A`). Sağ (`gap: 6dp`): **Birleşik `ConnectionPathStatusPill` (§16.2)** + kompakt **`IP`** çipi (`Icons.Rounded.Lan` `14dp` + `"IP"`, `contentDescription = "IP ile Bağlan"`, `minHeight = 40dp`, `#EFECE5`, `1dp #E4E2DC`) — böylece `USB Kablolu · 1 ms` ve `Uzaktan P2P · 32 ms` dar telefonlarda (`360dp`) kırpılmaz.
- `PeerConnectionSheet` (`SenkronScreen.kt`): Başlık **`"Bağlantı ve Eşleştirme"`** olarak güncellenir; özet kartı aktif yolu (`USB Kablolu / Ev Wi-Fi / Uzaktan P2P / Bluetooth`) gösterir ve `IP İLE BAĞLAN` satırının üstünde tek tık **`"Bluetooth ile Bağlan"`** ikincil satırı sunar.

#### B. Ana Sayfa Tek Bakış Hiyerarşisi (`HomeScreen.kt`, `padding = 16dp`, `spacedBy(12dp)`)
1. **Bağlamsal Eşleşmiş Bilgisayar Kartı (En Üstte — Kaydırmasız Tek Bakış):**
   - Kart: `#FFFFFF`, `1dp #E4E2DC`, `16dp` radius, `14dp 16dp` iç boşluk.
   - **Üst Satır:** `36dp` `#EFECE5` ikon kutusu (`Icons.Rounded.Computer`) + aktif kanala göre renkli `7dp` nokta + PC adı (`13.5sp` SemiBold `#18181B`) + tek satır mono alt bilgi (`JetBrains Mono 11.5sp`: `Windows · USB Kablolu · 1 ms` / `Windows · 192.168.1.110 · 4 ms` / `Windows · Uzaktan P2P · 32 ms` / `Windows · Bluetooth · 14 ms` / `Windows · Çevrimdışı`). Sağda bağlı P2P/BT iken kompakt **`"Bağlantıyı Kes"`** (`#EFECE5`/`#18181B`), LAN keşfedildiyse `"Bağlan"` (`#C85A32`), ve `"Eşleşmeyi Kaldır"` (`#B91C1C`).
   - **Bağlamsal Tek Alt Şerit (`1dp #E4E2DC` ayırıcı altında — YALNIZCA şu an geçerli olan TEK durum render edilir):**
     1. **USB Kablo Algılandı (ve henüz USB bağlı değil, kapatılmadıysa):** Kompakt şerit (`#EFECE5` dolgu, `1dp #C8C4BA`, `12dp` radius, `12dp` padding):
        - Üst satır: **`"Kablolu Bağlantı Hazır"`** (`Space Grotesk 13sp SemiBold #18181B`) + sağ üst kapat (`×`, `44dp` dokunma hedefi, `contentDescription = "Kapat"`).
        - Alt metin (`12sp #3F3F46`): `"Sıfır gecikme için USB paylaşımını açın — Wi-Fi kapalıyken de çalışır."`
        - Tam genişlik birincil CTA (`#C85A32`, `#FFFFFF`, `10dp` radius, `minHeight = 44dp`): **`"USB Paylaşımını Aç"`**.
     2. **Çevrimdışı (Bağlı değil, LAN keşfi yok, USB kablo uyarısı aktif değil):**
        - 1 satır rehber (`12.5sp #71717A`): **`"Farklı ağdasınız — doğrudan bağlanın"`**
        - (Varsa durum/hata şeridi: `#FEF3C7`/`#A16207` veya `#FEE2E2`/`#B91C1C`, `10dp` radius.)
        - **İkili Aksiyon Satırı** (`Row`, `spacedBy(8.dp)`, her ikisi `weight(1f)` + `heightIn(min = 44.dp)`, `10dp` radius):
          - Sol (Birincil): **`"Uzaktan Bağlan"`** (bağlanırken `"Bağlanıyor..."`) — `#C85A32` dolgu, `#FFFFFF` metin, `12.5sp` SemiBold.
          - Sağ (İkincil Slate): **`"Bluetooth ile Bağlan"`** (bağlanırken `"Bağlanıyor..."`) — `#EEF2F6` dolgu, `1dp #2B4C7E` (`%25`), `#2B4C7E` metin, `12.5sp` SemiBold.
     3. **Bluetooth ile Bağlı:**
        - Sakin 1 satır otomatik yükseltme notu (`#EEF2F6` dolgu, `10dp` radius, `9dp 12dp` padding): `6dp` `#2B4C7E` nokta + `12sp #2B4C7E`: **`"Ev Wi-Fi veya USB algılandığında bağlantı otomatik yükseltilir."`**
     4. **USB / Ev Wi-Fi / P2P ile Bağlı:** Ek alt şerit yok (kart kompakt `~72dp` kalır).
2. **4 Aktif Modül (`~534–598dp` içinde tamamı tek ekranda görünür):**
   - `ActiveNotesModuleCard` (`16dp` padding, kompakt `~160dp`).
   - 2 sütunlu `Row(spacedBy(10.dp))`: `Dosya Transferi` + `Ortak Pano`.
   - Kompakt yatay `Medya & Ekran` kartı (`~72dp`: sol ikon + başlık/durum + sağda `"Aç"` hapı).
3. **İkincil Bölüm (Kat Altı):**
   - `BackgroundAndPermissionsCard` (API 31+ cihazda 7. satır: **`"Bluetooth Cihaz Erişimi"`** / `"Wi-Fi olmadığında eşli bilgisayarınıza doğrudan Bluetooth ile bağlanır"` / `"İzin Ver"`).
   - `ConnectionSuitabilityCard` (§15.4).

#### C. Bluetooth Cihaz Seçici Alt Sayfası (`BluetoothPickerSheet` — `ModalBottomSheet`)
- Yüzey: `#FFFFFF`, üst köşeler `24dp`, `padding = 20dp`, `spacedBy(14dp)`.
- **Başlık:** **`"Bluetooth ile Bağlan"`** (`Space Grotesk 18sp Bold #18181B`) + alt metin `"Eşli bilgisayarınızı seçin. İnternet veya Wi-Fi gerekmez."` (`13sp #71717A`).
- **İzin / Kapalı Adaptör Durumları (varsa üstte tek kart):**
  - API 31+ `BLUETOOTH_CONNECT` yoksa: `#F9EBE5` kart `"Yakındaki eşli bilgisayarları görmek için Bluetooth izni gereklidir."` + `#C85A32` buton **`"Bluetooth İzni Ver"`** (`44dp` h).
  - BT adaptörü kapalıysa: `#FEF3C7` kart `"Bluetooth kapalı. Devam etmek için ayarlardan açın."`
- **Bölüm 1 — `EŞLİ BİLGİSAYARLAR` (`12sp` uppercase `#71717A`):**
  - `BluetoothClass.Device.Major.COMPUTER` cihazlar en üstte (kayıtlı `lastBtAddress` eşleşmesi en başta `#E7F4EE`/`#1E7A55` `"Kayıtlı"` rozetiyle).
  - Satır kartı: `#F7F6F2` dolgu, `1dp #E4E2DC`, `12dp` radius, `minHeight = 56dp`, `12dp 14dp` padding:
    - Sol: `36dp` `#EEF2F6` kutuda `Icons.Rounded.Computer` (`#2B4C7E`) + Cihaz Adı (`14sp` SemiBold `#18181B`) + alt satır `"Bilgisayar · Bluetooth"` (`12sp #71717A`, **ham MAC adresi yok**).
    - Sağ: **`"Bağlan"`** (`13sp` SemiBold `#2B4C7E`; bağlanırken `"Bağlanıyor..."` `#A16207`).
  - Boş liste: `#FAF9F6` kutu `"Sistemde eşli bilgisayar bulunamadı. Önce telefonunuzun Bluetooth ayarlarından bilgisayarınızı eşleyin."`
- **Bölüm 2 (Koşullu, Varsayılan Kapalı) — `"> Diğer Eşli Cihazlar ({N})"`:** Sınıflandırılmamış PC'ler için yedek erişim (kulaklık/hoparlör listeyi kirletmez).
- **Alt Sabit Eylem (`48dp` h, `12dp` radius):** `#EFECE5` dolgu, `1dp #E4E2DC`, `#18181B` `13sp` SemiBold: **`"Bluetooth Ayarlarını Aç"`** (`Settings.ACTION_BLUETOOTH_SETTINGS`).

#### D. Android `MediaScreen.kt` (ve `FilesScreen.kt`) Bluetooth Koruma Şeridi
- `MediaScreen.kt` içinde `PC Ekranı / Ekranımı Yansıt` seçicisinin hemen altında, yalnızca `isTrustedLive && connectionPath == ConnectionPath.BLUETOOTH` iken gösterilir:
  - Kart: `#EEF2F6` (`SlateWash`), `1dp solid #2B4C7E` (`%25`), `14dp` radius, `12dp 14dp` padding.
  - Üst satır: `8dp` `#2B4C7E` nokta + **`"Bluetooth Bağlantısı Aktif"`** (`Space Grotesk 13.5sp Bold #2B4C7E`) + sağda `#FFFFFF` zeminli **`"Önizleme"`** (`JetBrains Mono 10.5sp #2B4C7E`).
  - Gövde (`Plus Jakarta Sans 12.5sp`, `lineHeight = 18sp`, `#3F3F46`): `"2. Ekran ve canlı ses aktarımı için Ev Wi-Fi veya USB gereklidir. Bluetooth üzerinde fare ve klavye tam hızda çalışır; ekranı düşük hızlı önizleme olarak açabilirsiniz."`
- **Bağlı Davranışlar (`MediaScreen.kt`):**
  - `WifiBadgePill` aktif taşıma yoluna uyarlanır: USB iken **`"USB Kablolu · {rtt} ms"`** (`#EFECE5`/`#18181B`, `#1E7A55` nokta), BT iken **`"Bluetooth · {rtt} ms"`** (`#EEF2F6`/`#2B4C7E`).
  - `Ses Aç / Kapat` (normal ve tam ekran): BT'de `enabled = false`, `#EFECE5`/`#71717A`, etiket **`"Ses (Wi-Fi / USB Gerekli)"`**.
  - Ana yayın butonu (`PC Ekranını Başlat` / `Telefon Ekranını Yansıt`): BT'de etiket **`"Düşük Hızlı Önizleme Başlat"`** (`#2B4C7E` dolgu, `#FFFFFF` metin); dokunma modu & klavye kartları video kapalıyken bile %100 açık kalır.
- **`FilesScreen.kt` (>25 MB BT uyarısı):** BT aktifken 25 MB üstü dosya seçiminde engelleyici olmayan sakin `#EEF2F6`/`#2B4C7E` şerit/snackbar: `"Bluetooth üzerinden büyük dosya aktarımı yavaş olabilir (~200 KB/sn). Ev Wi-Fi veya USB önerilir."`






