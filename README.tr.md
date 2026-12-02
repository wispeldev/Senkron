<p align="right">
  <a href="README.md">English</a> · <b>Türkçe</b>
</p>

# Senkron

<p>
  <img src="https://img.shields.io/badge/s%C3%BCr%C3%BCm-1.1.3-C85A32?style=flat-square" alt="Sürüm 1.1.3" />
  <img src="https://img.shields.io/badge/Masa%C3%BCst%C3%BC-Rust-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Masaüstü: Rust" />
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-18181B?style=flat-square" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Android-8.0%2B-1E7A55?style=flat-square" alt="Android 8.0+" />
  <img src="https://img.shields.io/badge/E2EE-AES--256--GCM-2B4C7E?style=flat-square" alt="AES-256-GCM E2EE" />
  <img src="https://img.shields.io/badge/lisans-AGPLv3%20%7C%20Ticari-71717A?style=flat-square" alt="AGPLv3 / Ticari Lisans" />
</p>

Windows bilgisayarınız ile Android telefonunuz arasında **bulut sunucusu olmadan**, uçtan uca şifreli (**AES-256-GCM**) çalışan **anlık ortak pano, otomatik ekran görüntüsü aktarımı, notlar, dosya transferi, ekran yansıtma, 2. ekran ve çift yönlü uzaktan kontrol** uygulaması. Her iki platformda da varsayılan **Warm Obsidian Koyu Tema** (tek tıkla Açık/Koyu tema geçişi) ve canlı **Türkçe / İngilizce** dil desteği sunar.

<p align="center">
  <img src="docs/screenshots/hero_overview.png" alt="Senkron Genel Bakış" width="100%" />
</p>

## Neler Yapabilirsiniz?

- **Wi-Fi Olmasa Bile Bağlantı ve Görüntü Aktarımı (P2P / Mobil Veri / USB / Bluetooth):**
  Telefon ve bilgisayar **bir kez Wi-Fi üzerinden eşleştikten sonra**, telefon Wi-Fi'dan çıkıp **mobil veriye (4G/5G)** veya bambaşka bir ağa geçse bile eşleşme korunur. Senkron, şifreli **P2P (Uzaktan Erişim)** üzerinden otomatik olarak yeniden bağlanır; uzaktan ekran izleme, uzaktan kontrol, dosya transferi, notlar ve ortak pano kesintisiz çalışmaya devam eder. En hızlı kanal her zaman otomatik seçilir: **`USB > Wi-Fi > P2P > Bluetooth`**.
- **Anlık Çift Yönlü Ortak Pano & Otomatik Ekran Görüntüsü Aktarımı:**
  - Telefonda bir metin/bağlantı kopyaladığınızda veya **ekran görüntüsü aldığınız o an**, içerik aynı anda bilgisayarın panosuna aktarılır (`Ctrl + V` ile anında yapıştırabilirsiniz).
  - Aynı şekilde bilgisayarda bir metin veya **ekran görüntüsü (`Win + Shift + S` / `PrtScn`)** kopyaladığınız an, otomatik olarak telefonunuzun panosuna düşer.
- **Çift Yönlü Uzaktan Kontrol (Telefon ↔ Bilgisayar):**
  - **Telefondan Bilgisayarı Kontrol Etme:** PC ekranını izlerken doğrudan dokunarak **Sol Tık**, **Sağ Tık** (veya uzun basma), **Çift Tık**, **Sürükle-Bırak** ve **Bilgisayar Klavyesi** ile bilgisayarı uzaktan yönetin.
  - **Bilgisayardan Telefonu Kontrol Etme:** Telefon ekranını PC'de izlerken fare ve klavyeyle yönetin; tek tıkla **Geri, Ana Ekran, Son Uygulamalar, Ses Aç/Kıs ve Ekran Kilitle** komutlarını gönderin.
- **Ekran Yansıtma & Gerçek 2. Ekran Modu:** PC ekranını telefonda 60 FPS H.264 ile izleyin veya sanal ekran sürücüsü (`MttVDD`) ile telefonunuzu/tabletinizi Windows için genişletilmiş **2. monitör** olarak kullanın.
- **Not Defteri & Hızlı Dosya Transferi:** Renkli not kartları anlık eşitlenir; dosyalar SHA-256 doğrulamasıyla yüksek hızda çift yönlü aktarılır.

### Alternatiflerle Karşılaştırma

| Özellik | **Senkron** | Phone Link | KDE Connect | Spacedesk |
| :--- | :---: | :---: | :---: | :---: |
| **Açık Kaynak & Bulutsuz** | Evet (AGPLv3) | Hayır | Evet | Hayır |
| **Uçtan Uca Şifreli (AES-256-GCM)** | Evet | Bulut üzerinden | Yerel TLS | Hayır |
| **Wi-Fi Olmadan (P2P / Mobil Veri)** | Evet | Bulut | Hayır | Hayır |
| **USB + Wi-Fi + P2P + Bluetooth** | Evet | Wi-Fi / Bulut | Wi-Fi / BT | Wi-Fi / USB |
| **Otomatik Ekran Görüntüsü → Pano** | Evet (Çift Yönlü) | Kısmi | Manuel | Hayır |
| **60 FPS Ekran Yansıtma & 2. Ekran** | Evet | Yalnız Telefon | Hayır | Evet |
| **Çift Yönlü Uzaktan Kontrol (PC ↔ Tel)** | Evet | Yalnız Telefon | Yalnız PC | Yalnız Dokunma |

---

## İndirme

Hazır kurulum dosyalarını (`senkron-desktop.exe` ve `Senkron.apk`) bu deponun **GitHub Releases** sayfasından indirebilir veya aşağıdaki adımlarla doğrudan kaynak koddan derleyebilirsiniz.

---

## Nasıl Kullanılır?

### 1. İlk Eşleştirme (Tek Seferlik — Wi-Fi Üzerinden)
Windows'ta ve Android'de **Senkron** uygulamasını açın. Aynı Wi-Fi ağındayken cihazlar birbirini otomatik keşfeder. Bilgisayar ekranında beliren **2 basamaklı sayıyı** telefonda seçtiğinizde cihazlar **AES-256-GCM** anahtarıyla güvenli şekilde eşleşir.

### 2. Wi-Fi'dan Çıksanız Bile Uzaktan Erişim (P2P)
İlk eşleştirme tamamlandıktan sonra bilgisayarınızda **Uzaktan Erişim** anahtarı açık olduğu sürece telefonunuz Wi-Fi'a bağlı olmasa bile (mobil veri veya dışarıdaki başka bir Wi-Fi üzerinden) bilgisayara şifreli P2P ile otomatik bağlanır; görüntü aktarımı, uzaktan kontrol, pano ve dosya transferi çalışmaya devam eder.

### 3. Kablolu (USB) veya Bluetooth Yedek Kanal
- **USB Kablosu:** En düşük gecikme ve 20 Mbps'e kadar ekran akışı için telefonu USB ile bağlayıp ana sayfadaki **USB Paylaşımını Aç** butonuna dokunun (Wi-Fi kapalıyken de çalışır).
- **Bluetooth:** İnternet ve Wi-Fi yokken yakın mesafede eşli cihazlar arasında otomatik yedek kanal olarak devreye girer.

---

## Arayüz ve Buton Rehberi

### Windows Masaüstü (Ana Çalışma Alanı)

<p align="center">
  <img src="docs/screenshots/desktop_home.png" alt="Windows Masaüstü Ana Çalışma Alanı" width="100%" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **Bağlantı Durumu** | Aktif bağlantı durumunu (`Cihaz Aranıyor...`, `Bağlı`) canlı gösterir. |
| **2** | **IP ile Bağlan** | Yerel ağdaki Android cihaza manuel IP/port ile doğrudan bağlantı kurar. |
| **3** | **Bağlantı Kanalları** | `USB`, `Wi-Fi`, `P2P` ve `Bluetooth` taşıma kanallarının anlık hazırlık durumunu gösterir. |
| **4** | **Uzaktan Erişim / Bluetooth** | Wi-Fi dışından (mobil veri/farklı ağ) P2P erişimini ve Bluetooth yedek kanalını tek tıkla açıp kapatır. |
| **5** | **> Gelişmiş** | P2P ağ uygunluk testi, Windows arka plan servisi (`SenkronService`) ve gelişmiş bağlantı ayarlarını açar. |
| **6** | **Not Defterini Aç** | Renkli not kartları, sabitleme ve anlık eşitleme ekranını açar. |
| **7** | **Eşleşmiş Cihazlar** | Güvenli eşleşmesi tamamlanmış telefon/tabletleri listeler; tek tıkla bağlantı veya kaldırma sunar. |
| **8** | **Dosya Transferini Aç** | Çift yönlü dosya gönderimi, sürükle-bırak ve otomatik kabul ayarlarını açar. |
| **9** | **Ortak Panoyu Aç** | Bilgisayar ↔ telefon arasında anlık aktarılan metin, link ve ekran görüntüsü pano geçmişini yönetir. |
| **10** | **Medya & Ekranı Aç** | **Telefonu İzle (PC'den Uzaktan Kontrol)**, **PC Ekranını Paylaş** ve **2. Ekran Modu (MttVDD)** ile ses aktarımını açar. |

---

### Ana Sayfa (Android)

<p align="center">
  <img src="docs/screenshots/android_home.png" alt="Android Ana Sayfa" width="340" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **Bağlantı Durumu** | Aktif bağlantı durumunu (`Ev Wi-Fi · 5 ms`, `USB Kablolu · 4 ms`, `P2P`, `Bluetooth`) gösterir. |
| **2** | **IP** | Bilgisayara yerel IP adresiyle manuel bağlantı penceresini açar. |
| **3** | **USB Paylaşımını Aç** | Sıfır gecikmeli kablolu bağlantı için Android USB tethering ayarını açar. |
| **4** | **Not Defterini Aç** | Bilgisayar ile anlık eşitlenen renkli not kartları ekranını açar. |
| **5** | **Dosya Transferi → Aç** | Dosya gönderme, otomatik kabul ve kayıt klasörü ayarlarına gider. |
| **6** | **Ortak Pano → Aç** | Cihazlar arası anlık paylaşılan metin, link ve ekran görüntüsü pano geçmişini açar. |
| **7** | **Medya & Ekran → Aç** | PC ekranını izleme, uzaktan kontrol ve telefon ekranını PC'ye yansıtma ekranını açar. |

---

### Arka Plan Pano, Otomatik Ekran Görüntüsü ve Ağ Dışı Erişim (Android)

<p align="center">
  <img src="docs/screenshots/android_permissions.png" alt="Android Arka Plan Pano ve İzinler" width="340" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **Canlı Kanal Göstergesi** | Aktif bağlantı yolunu ve gecikmeyi (`USB Kablolu · 4 ms`, `Ev Wi-Fi`, `P2P`) anlık gösterir. |
| **2** | **Ekran Görüntüsü Algılama** | Telefonda ekran görüntüsü aldığınız o an görseli otomatik olarak bilgisayarın panosuna gönderir. |
| **3** | **Arka Plan Otomatik Pano (Üstte Gösterme)** | Başka bir uygulamadayken kopyaladığınız metinlerin anında PC panosuna iletilmesini sağlar. |
| **4** | **Otomatik Arka Plan Pano (Erişilebilirlik)** | Hem arka plan kopyalama olaylarını yakalar hem de PC'den telefonu uzaktan kontrol etmeyi mümkün kılar. |
| **5** | **Bluetooth Cihaz Erişimi** | Wi-Fi olmadığında eşli bilgisayarınıza doğrudan Bluetooth üzerinden bağlanır. |
| **6** | **Bağlantı Uygunluğunu Test Et** | Wi-Fi dışından (mobil veri / farklı ağ) P2P uzaktan erişim ve görüntü aktarımı uygunluğunu test eder. |

---

### Medya, 2. Ekran ve Çift Yönlü Uzaktan Kontrol

<p align="center">
  <img src="docs/screenshots/android_media.png" alt="Android Medya ve Uzaktan Kontrol" width="340" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **PC Ekranı / Ekranımı Yansıt** | Bilgisayar ekranını telefonda izleyip kontrol etme ile telefon ekranını bilgisayara yansıtma arasında geçiş yapar. |
| **2** | **Bağlantı Telemetrisi** | Aktif bağlantı bandını ve hızını (`2.4 GHz / 5 GHz · Mbps`) canlı gösterir. |
| **3** | **Bilgisayara Bağlan** | Canlı ekran akışını (H.264 / uyarlamalı bit hızı — Wi-Fi, USB veya ağ dışı P2P üzerinden) başlatır/durdurur. |
| **4** | **Tam Ekran** | Akışı yatay tam ekran moduna alır; 2. monitör ve uzaktan kontrol için idealdir. |
| **5** | **Otomatik / Hızlı / Dengeli / Net** | Ağ durumuna göre görüntü çözünürlüğü ve bit hızı ön ayarını değiştirir. |
| **6** | **PC Karart (%5)** | Ekran parlaklığını gizlilik veya pil tasarrufu için tek dokunuşla %5'e düşürür. |
| **7** | **Dokunma Modu & Bilgisayar Klavyesi** | Ekrana dokunuşları **Sol Tık**, **Sağ Tık** (uzun basma), **Çift Tık** veya **Sürükle** olarak bilgisayara iletir; hemen altındaki **Bilgisayar Klavyesi** ile metin/tuş gönderir. |

---

### Dosya Transferi

<p align="center">
  <img src="docs/screenshots/android_files.png" alt="Android Dosya Transferi" width="340" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **Dosya Seç ve Gönder** | Telefondan bir veya birden fazla dosya seçip bilgisayara gönderir. |
| **2** | **Otomatik Kabul** | Açıkken bilgisayardan gelen dosyalar onay sormadan doğrudan kaydedilir. |
| **3** | **Klasör Seç** | Gelen dosya ve görsellerin kaydedileceği klasörü özelleştirir (varsayılan: `Downloads/Senkron`). |
| **4** | **Tamamlananlar** | Alınan ve gönderilen dosyaların geçmişini ve durumunu listeler. |

---

### Not Defteri

<p align="center">
  <img src="docs/screenshots/android_notes.png" alt="Android Not Defteri" width="340" />
</p>

| No | Buton / Alan | Ne İşe Yarar? |
| :-: | :--- | :--- |
| **1** | **Notlarda Ara** | Başlık ve içerik içinde anlık arama yapar. |
| **2** | **Tüm Notlar / Sabitlenenler** | Tüm notları veya yalnızca üstte sabitlenmiş önemli notları filtreler. |
| **3** | **Not Kartı & Sabitle** | Kartın üzerine dokunarak düzenleyin, iğne ikonuyla notu üste sabitleyin. |
| **4** | **+ Yeni Not** | Yeni not oluşturur; yazarken eş zamanlı olarak bilgisayara aktarılır. |

---

## Kurulum, Derleme ve Sorun Giderme

<details>
<summary><b>Windows Masaüstü (Rust) — Derleme Adımları</b></summary>

Gereksinimler: **Rust** (stable, MSVC) — Windows 10/11 (x64)

```powershell
cd desktop
cargo test
cargo build --release
```

Çıktı dosyası: `desktop/target/release/senkron-desktop.exe`

</details>

<details>
<summary><b>Android (Kotlin / Jetpack Compose) — Derleme Adımları</b></summary>

Gereksinimler: **JDK 17** ve **Android SDK (API 35)**

```bash
cd android
./gradlew compileDebugKotlin lintDebug
./gradlew assembleDebug
```

Release APK imzalamak için `android/keystore.properties` dosyasını oluşturup (`.gitignore` ile hariç tutulur) `storeFile`, `storePassword`, `keyAlias`, `keyPassword` alanlarını tanımlayabilir ve `./gradlew assembleRelease` çalıştırabilirsiniz.

</details>

<details>
<summary><b>Sanal 2. Ekran Sürücüsü (MttVDD)</b></summary>

Windows'ta gerçek **"Uzat (Extend)"** 2. monitör için [drivers/vdd/README.md](drivers/vdd/README.md) yönergelerini izleyin veya `drivers/vdd/install_vdd.ps1` betiğini çalıştırın. Betik, resmi ve imzalı [Virtual Display Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver) sürümünü upstream kaynaktan indirerek kurulumu başlatır.

</details>

<details>
<summary><b>Sorun Giderme / SSS</b></summary>

- **Cihazlar Wi-Fi'da birbirini görmüyor:** İki cihazın aynı alt ağda (AP izolasyonu kapalı) olduğundan ve Windows Güvenlik Duvarı'nda `UDP 45871` ile `TCP 45872` portlarına izin verildiğinden emin olun; gerekirse **IP** butonuyla manuel bağlanın.
- **Ağ dışı P2P bağlanmıyor:** Android veya masaüstündeki (`> Gelişmiş`) **Bağlantı Uygunluğunu Test Et** aracını çalıştırın. İki uçta aynı anda katı simetrik NAT / operatör CGNAT varsa doğrudan UDP delme engellenebilir.
- **Arka plan pano eşitlemesi duruyor (Xiaomi / Samsung / Huawei):** Android **Arka Plan ve İzinler** kartından **Pil Optimizasyonu Kapat** ve **Erişilebilirlik** izinlerini aktif tutun.

</details>

---

## Teknik Belgeler, Güvenlik & Lisanslama

- **Protokol Spesifikasyonu:** [PROTOCOL.md](PROTOCOL.md)
- **Tasarım Sistemi:** [DESIGN.md](DESIGN.md)
- **Güvenlik Politikası:** [SECURITY.md](SECURITY.md)
- **Açık Kaynak Lisansı:** [GNU AGPLv3](LICENSE) — bireysel, eğitim ve AGPLv3 uyumlu açık kaynak kullanımı için tamamen ücretsizdir.
- **Ticari Lisans:** Senkron'u kapalı kaynaklı veya ticari bir ürüne/hizmete AGPLv3 yükümlülükleri olmadan dahil etmek isterseniz ticari lisans için **wispeldev@gmail.com** adresinden iletişime geçebilirsiniz.
