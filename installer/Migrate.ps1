# Manuelle Übernahme der bisherigen portablen Installation mit PowerShell 7.
[CmdletBinding()]
param(
    [string]$Source = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Fono'),
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Fono')
)
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion.Major -lt 7) { throw 'PowerShell 7 erforderlich.' }
$Source = (Resolve-Path -LiteralPath $Source).Path
$oldClips = Join-Path $Source 'Clips'
$newClips = Join-Path $Destination 'Clips'
$profilePath = Join-Path $Destination 'fono.json'
if (Test-Path -LiteralPath $profilePath) { throw 'Zielprofil vorhanden. Keine Änderung.' }
$profileData = Get-Content -LiteralPath (Join-Path $Source 'fono.json') -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
if ($profileData -isnot [System.Collections.IDictionary]) { throw 'Ungültiges Profil.' }
New-Item -ItemType Directory -Path $newClips -Force | Out-Null
if (Test-Path -LiteralPath $oldClips) {
    foreach ($file in Get-ChildItem -LiteralPath $oldClips -File) {
        if ($file.Extension -notin '.mp3','.wav','.ogg','.flac','.m4a','.aac') { continue }
        $dest = Join-Path $newClips $file.Name
        if (!(Test-Path -LiteralPath $dest)) { [IO.File]::Copy($file.FullName, $dest, $false) }
        if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $dest).Hash) {
            throw "Dateikonflikt bei $dest. Original bleibt erhalten."
        }
    }
}
function Convert-FonoClipPath([string]$Value) {
    if ([IO.Path]::GetDirectoryName($Value) -eq $oldClips) {
        return Join-Path $newClips ([IO.Path]::GetFileName($Value))
    }
    return $Value
}
if ($profileData.Contains('files')) {
    $profileData.files = @(foreach ($path in $profileData.files) { Convert-FonoClipPath $path })
}
if ($profileData.downloads) {
    foreach ($url in @($profileData.downloads.Keys)) {
        $profileData.downloads[$url] = Convert-FonoClipPath $profileData.downloads[$url]
    }
}
if ($profileData.shortcuts) {
    foreach ($key in @($profileData.shortcuts.Keys)) {
        if ($key.StartsWith('cue:')) { continue }
        $newKey = Convert-FonoClipPath $key
        if ($newKey -ne $key) {
            $profileData.shortcuts.Add($newKey, $profileData.shortcuts[$key])
            $profileData.shortcuts.Remove($key)
        }
    }
}
$temp = Join-Path $Destination ([IO.Path]::GetRandomFileName())
$profileData | ConvertTo-Json -Depth 40 | Set-Content -LiteralPath $temp -Encoding utf8NoBOM
[IO.File]::Move($temp, $profilePath, $false)
