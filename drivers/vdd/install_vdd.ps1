# Senkron — Sanal 2. Ekran Sürücüsü (MttVDD) Kurulum Betiği
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$xmlSrc = Join-Path $here "vdd_settings.xml"

Write-Host "=== Senkron Sanal 2. Ekran Surucusu (MttVDD) Kurulumu ===" -ForegroundColor Cyan

# Yönetici değilse kendini görünür UAC penceresiyle yeniden başlat
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "Yonetici izni isteniyor (UAC penceresinde Evet'e basin)..." -ForegroundColor Yellow
    Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"" -Verb RunAs -Wait
    exit 0
}

New-Item -ItemType Directory -Force -Path "C:\VirtualDisplayDriver" | Out-Null
if (Test-Path $xmlSrc) {
    Copy-Item -Path $xmlSrc -Destination "C:\VirtualDisplayDriver\vdd_settings.xml" -Force
}

$existing = Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match "MTTVDD" -and $_.Status -eq "OK" }
if ($existing) {
    Write-Host "MttVDD sanal ekran surucusu zaten kurulu ve aktif." -ForegroundColor Green
} else {
    Write-Host "Resmi Virtual Display Driver (VirtualDrivers/Virtual-Display-Driver) surumu kontrol ediliyor..." -ForegroundColor Cyan
    $releaseUrl = "https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/latest"
    try {
        $apiUrl = "https://api.github.com/repos/VirtualDrivers/Virtual-Display-Driver/releases/latest"
        $release = Invoke-RestMethod -Uri $apiUrl -Headers @{ "User-Agent" = "Senkron-VDD-Installer" } -TimeoutSec 20
        $asset = $release.assets | Where-Object { $_.name -match "setup.*\.exe$|installer.*\.exe$|\.msi$" } | Select-Object -First 1
        if ($asset) {
            $tmpInstaller = Join-Path $env:TEMP $asset.name
            Write-Host "Indiriliyor: $($asset.name)..." -ForegroundColor Cyan
            Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tmpInstaller -UseBasicParsing
            Write-Host "Kurulum baslatiliyor... Windows Guvenligi penceresinde YUKLE'ye tiklayin." -ForegroundColor Green
            Start-Process -FilePath $tmpInstaller -Wait
        } else {
            Write-Host "Otomatik kurulum dosyasi bulunamadi. Resmi indirme sayfasi aciliyor: $releaseUrl" -ForegroundColor Yellow
            Start-Process $releaseUrl
        }
    } catch {
        Write-Host "Indirme sirasinda hata olustu: $($_.Exception.Message)" -ForegroundColor Yellow
        Write-Host "Resmi surucu sayfasini manuel acin: $releaseUrl" -ForegroundColor Yellow
        Start-Process $releaseUrl
    }
}

Start-Sleep -Seconds 2
$displays = Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq "OK" }
Write-Host ""
Write-Host "Aktif Goruntu Bagdastiricilari:" -ForegroundColor Cyan
$displays | Select-Object FriendlyName, Status, InstanceId | Format-Table -AutoSize

Write-Host "Windows 'Uzat (Extend)' modu etkinlestiriliyor..." -ForegroundColor Cyan
Start-Process "DisplaySwitch.exe" -ArgumentList "/extend"
Start-Sleep -Seconds 2

Add-Type -AssemblyName System.Windows.Forms
Write-Host "Algilanan Ekranlar:" -ForegroundColor Green
[System.Windows.Forms.Screen]::AllScreens | Select-Object DeviceName, Primary, Bounds | Format-Table -AutoSize

Write-Host "Islem tamamlandi. Senkron -> Medya & Ekran -> 2. Ekran Modu'ndan 'Monitorleri Yenile'ye basin." -ForegroundColor Green
Read-Host "Kapatmak icin Enter'a basin"
