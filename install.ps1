$ErrorActionPreference = 'Stop'

$Repo = 'sidhantjohnaind/aether-mpd'
$InstallDir = Join-Path $env:LOCALAPPDATA 'AetherMPD'
$ExePath = Join-Path $InstallDir 'aether-mpd.exe'
$DownloadUrl = "https://github.com/$Repo/releases/latest/download/aether-mpd.exe"

Write-Host "==> Installing Aether MPD to $InstallDir..." -ForegroundColor Cyan
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

$Running = Get-Process -Name 'aether-mpd', 'mpd-controller' -ErrorAction SilentlyContinue
if ($Running) {
    Write-Host "==> Closing running instance..."
    $Running | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

Invoke-WebRequest -Uri $DownloadUrl -OutFile $ExePath -UseBasicParsing

$StartMenu = [Environment]::GetFolderPath('Programs')
$ShortcutPath = Join-Path $StartMenu 'Aether MPD.lnk'
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $ExePath
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = 'Aether MPD Controller'
$Shortcut.Save()

$DesktopShortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Aether MPD.lnk'
$Desk = $WshShell.CreateShortcut($DesktopShortcut)
$Desk.TargetPath = $ExePath
$Desk.WorkingDirectory = $InstallDir
$Desk.Description = 'Aether MPD Controller'
$Desk.Save()

Write-Host "==> Installed binary: $ExePath" -ForegroundColor Green
Write-Host "==> Created Start Menu & Desktop shortcuts ('Aether MPD')." -ForegroundColor Green
Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
