param([switch]$CheckOnly, [string]$Library = 'FonoDirect.dll')
# This part runs without elevation. Only manage the filters in Fono's own file.
$ErrorActionPreference = 'Stop'
# Each effect build has its own file name, so Equalizer APO can switch to a
# new version while the old DLL is still loaded by the audio engine.
if ($Library -notmatch '^FonoDirect(-[0-9A-F]{8})?\.dll$') {throw 'Ungültiger Effektname.'}
$config = 'C:\Program Files\EqualizerAPO\config\config.txt'
$filters = Join-Path (Split-Path -Parent $config) 'Fono-Direct.txt'
$marker = '# Fono - no playback processing. Capture filters will be device specific.'
$include = 'Include: Fono-Direct.txt'
$current = [IO.File]::ReadAllText($config).Trim()
if ($current -notin @("",$marker,$include)) {throw 'config.txt wurde angepasst. Vorhandene Einstellungen bleiben erhalten.'}
$header = '# Fono Direct v1 - managed capture filters'
$ids = @()
if (Test-Path -LiteralPath $filters) {
    $old = [IO.File]::ReadAllLines($filters)
    if ($old[0] -ne $header) {throw 'Fremde Filterdatei wird nicht ersetzt.'}
    foreach ($line in $old) {
        if ($line -match '^Device: (\{[0-9a-f-]{36}\})$') {$ids += $Matches[1]}
    }
}
# Include new physical capture devices explicitly enabled in Device Selector.
$capture = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
foreach ($device in Get-ChildItem -LiteralPath $capture) {
    $id = $device.PSChildName
    if (!(Test-Path -LiteralPath "HKLM:\SOFTWARE\EqualizerAPO\Child APOs\$id")) {continue}
    $properties = Get-ItemProperty -LiteralPath (Join-Path $device.PSPath 'Properties')
    $name = $properties.'{a45c254e-df1c-4efd-8020-67d146a850e0},2' + ' ' + $properties.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
    if ($name -notmatch 'virtual|voicemod|steam streaming|vb-audio|stereo ?mix|loopback|voicemeeter') {$ids += $id}
}
$used = @{}
$content = @($header)
foreach ($id in ($ids | Sort-Object -Unique)) {
    $guid = ([Guid]::ParseExact($id,'B')).ToString('B').ToUpperInvariant()
    $slot = [Convert]::ToInt32($guid.Substring(1,5),16)+1
    if ($used.ContainsKey($slot)) {throw "Doppelte Mikrofon-ID bei $guid"}
    $used[$slot] = $guid
    $value = ($slot / 1048576.0).ToString('F12',[Globalization.CultureInfo]::InvariantCulture)
    $content += "Device: $guid", 'Stage: capture', "VSTPlugin: Library $Library Slot $value"
}
if ($CheckOnly) { $content; return }
if (!(Test-Path -LiteralPath (Join-Path 'C:\Program Files\EqualizerAPO\VSTPlugins' $Library))) {throw "$Library fehlt."}
$utf8 = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllLines($filters,[string[]]$content,$utf8)
if ($current -ne $include) {[IO.File]::WriteAllText($config, $include + [Environment]::NewLine, $utf8)}
