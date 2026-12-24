param([switch]$CheckOnly, [string]$Library = 'FonoDirect.dll')
# This part runs without elevation. Only manage the filters in Fono's own file.
$ErrorActionPreference = 'Stop'
# Each effect build has its own file name, so Equalizer APO can switch to a
# new version while the old DLL is still loaded by the audio engine.
if ($Library -notmatch '^FonoDirect(-[0-9A-F]{8})?\.dll$') {throw 'Invalid effect name.'}
$config = 'C:\Program Files\EqualizerAPO\config\config.txt'
$filters = Join-Path (Split-Path -Parent $config) 'Fono-Direct.txt'
$marker = '# Fono - no playback processing. Capture filters will be device specific.'
$include = 'Include: Fono-Direct.txt'
$current = [IO.File]::ReadAllText($config).Trim()
# Equalizer APO installs this example itself. Nobody has changed anything yet.
$factory = '^Preamp: -6 dB\s+Include: example\.txt(\s+GraphicEQ:(\s*\d+ 0;?)+)?$'
if ($current -in @("",$marker)) {
    $next = $include
} elseif ($current -match ('(?m)^\s*' + [Regex]::Escape($include) + '\s*$')) {
    $next = $current
} elseif ($current -match $factory) {
    # Playback keeps the example as before, the microphone stays free of it.
    $next = (@('Stage: post-mix',$current,$include) -join [Environment]::NewLine)
} else {
    throw 'config.txt has custom settings. They stay untouched.'
}
$header = '# Fono Direct v1 - managed capture filters'
$ids = @()
if (Test-Path -LiteralPath $filters) {
    $old = [IO.File]::ReadAllLines($filters)
    if ($old[0] -ne $header) {throw 'The filter file belongs to someone else and is not replaced.'}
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
    if ($used.ContainsKey($slot)) {throw "Duplicate microphone ID at $guid"}
    $used[$slot] = $guid
    $value = ($slot / 1048576.0).ToString('F12',[Globalization.CultureInfo]::InvariantCulture)
    $content += "Device: $guid", 'Stage: capture', "VSTPlugin: Library $Library Slot $value"
}
if ($CheckOnly) { $content; return }
if (!(Test-Path -LiteralPath (Join-Path 'C:\Program Files\EqualizerAPO\VSTPlugins' $Library))) {throw "$Library is missing."}
$utf8 = [Text.UTF8Encoding]::new($false)
[IO.File]::WriteAllLines($filters,[string[]]$content,$utf8)
if ($current -ne $next) {[IO.File]::WriteAllText($config, $next + [Environment]::NewLine, $utf8)}
