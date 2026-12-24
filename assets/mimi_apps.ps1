$ErrorActionPreference = 'Stop'
$mode = if ($args.Count -gt 0) { $args[0] } else { 'apply' }
$base = Join-Path $env:LOCALAPPDATA 'MimiTyph\ShortcutBackups'
$mapFile = Join-Path $base 'backup-map.json'
$assetDir = Join-Path $PSScriptRoot 'assets'
$desktop = [Environment]::GetFolderPath('Desktop')
$start = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'

if ($mode -eq 'restore') {
    if (!(Test-Path $mapFile)) { Write-Output 'Нет резервных копий ярлыков.'; exit 0 }
    $entries = Get-Content -Raw -LiteralPath $mapFile | ConvertFrom-Json
    $restored = 0
    foreach ($entry in $entries) {
        if (Test-Path -LiteralPath $entry.Backup) {
            $parent = Split-Path -Parent $entry.Original
            if (!(Test-Path $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
            Copy-Item -LiteralPath $entry.Backup -Destination $entry.Original -Force
            $restored++
        }
    }
    Write-Output "Восстановлено ярлыков: $restored"
    exit 0
}

$rules = @(
    @{ Words = @('brave','chrome','firefox','msedge','opera','vivaldi','browser'); Icon = 'app_browser.ico' },
    @{ Words = @('discord','telegram','whatsapp','viber','skype','slack','zoom'); Icon = 'app_messenger.ico' },
    @{ Words = @('steam','roblox','minecraft','epicgames','riotclient','game'); Icon = 'app_games.ico' },
    @{ Words = @('spotify','vlc','music','obs','sharex','media'); Icon = 'app_media.ico' }
)
$folders = @($desktop, $start) | Where-Object { Test-Path $_ }
$ws = New-Object -ComObject WScript.Shell
$entries = @()
if (Test-Path $mapFile) { try { $entries = @(Get-Content -Raw -LiteralPath $mapFile | ConvertFrom-Json) } catch { $entries = @() } }
$known = @{}
foreach ($e in $entries) { $known[$e.Original.ToLowerInvariant()] = $true }
$changed = 0
foreach ($folder in $folders) {
    Get-ChildItem -LiteralPath $folder -Filter '*.lnk' -File -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
        $shortcutPath = $_.FullName
        try {
            $shortcut = $ws.CreateShortcut($shortcutPath)
            $target = [string]$shortcut.TargetPath
            $haystack = ($_.BaseName + ' ' + $target).ToLowerInvariant()
            $selected = $null
            foreach ($rule in $rules) {
                foreach ($word in $rule.Words) {
                    if ($haystack.Contains($word)) { $selected = $rule.Icon; break }
                }
                if ($selected) { break }
            }
            if (!$selected) { return }
            $iconPath = Join-Path $assetDir $selected
            if (!(Test-Path $iconPath)) { return }
            if (!$known.ContainsKey($shortcutPath.ToLowerInvariant())) {
                if (!(Test-Path $base)) { New-Item -ItemType Directory -Path $base -Force | Out-Null }
                $backup = Join-Path $base (([guid]::NewGuid().ToString()) + '.lnk')
                Copy-Item -LiteralPath $shortcutPath -Destination $backup
                $entries += [pscustomobject]@{ Original = $shortcutPath; Backup = $backup }
                $known[$shortcutPath.ToLowerInvariant()] = $true
            }
            $shortcut.IconLocation = "$iconPath,0"
            $shortcut.Save()
            $changed++
        } catch { }
    }
}
if (!(Test-Path $base)) { New-Item -ItemType Directory -Path $base -Force | Out-Null }
$entries | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $mapFile -Encoding UTF8
Write-Output "Обновлено ярлыков: $changed. Резервные копии сохранены."
