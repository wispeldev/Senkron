# Senkron — Sanal 2. Ekran Sürücüsü (`drivers/vdd`)

Bu klasör, Windows'ta gerçek **"Uzat (Extend)"** 2. monitör oluşturmak için açık kaynaklı ve SignPath imzalı **Virtual Display Driver (`MttVDD`, VirtualDrivers / MikeTheTech)** yapılandırma ve kurulum betiklerini içerir.

> Açık kaynak lisans uyumluluğu ve güvenlik amacıyla üçüncü parti `.exe` / `.dll` / `.cat` ikili dosyaları bu repoda barındırılmaz.

## İçindekiler
- `vdd_settings.xml` — Çözünürlük ve yenileme hızı ayarları (`C:\VirtualDisplayDriver\vdd_settings.xml` konumuna kopyalanır)
- `install_vdd.ps1` — Resmi upstream [Virtual-Display-Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/latest) sürümünü indirip (veya yerel dosyaları kullanarak) kurulumu başlatan betik
- `uninstall_vdd.ps1` — Windows yerleşik `pnputil` aracıyla `Root\MttVDD` aygıtını kaldıran betik

## Kurulum
1. `install_vdd.ps1` dosyasına sağ tıklayıp **PowerShell ile Çalıştır** deyin (veya Senkron içindeki **2. Ekran Modu → Sanal Ekran Kur (MttVDD)** butonuna tıklayın).
2. Yönetici (UAC) onayını verin; betik `vdd_settings.xml` dosyasını yerleştirecek ve resmi Virtual Display Driver kurulumunu başlatacaktır.
3. Kurulumdan sonra `DisplaySwitch /extend` çalışır ve Senkron **2. Ekran Modu** içinde **Ekran 2** görünür.

## Lisans / Kaynak
- Upstream: [VirtualDrivers / Virtual-Display-Driver](https://github.com/VirtualDrivers/Virtual-Display-Driver) (MIT Lisansı, SignPath Foundation imzalı sürücü).
