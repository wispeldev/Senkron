# Senkron — Sanal 2. Ekran Sürücüsü (MttVDD) Kaldırma Betiği
$ErrorActionPreference = "Stop"

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"" -Verb RunAs -Wait
    exit 0
}

Write-Host "MttVDD sanal ekran surucusu kaldiriliyor..." -ForegroundColor Yellow
$vddDevices = Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match "MTTVDD" }
if (-not $vddDevices) {
    Write-Host "Kurulu MttVDD sanal ekran aygiti bulunamadi." -ForegroundColor Cyan
} else {
    foreach ($dev in $vddDevices) {
        Write-Host "Kaldiriliyor: $($dev.InstanceId)"
        & pnputil.exe /remove-device "$($dev.InstanceId)"
    }
}

Start-Sleep -Seconds 1
Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | Select-Object FriendlyName, Status, InstanceId | Format-Table -AutoSize
Read-Host "Kapatmak icin Enter'a basin"
