param(
    [Parameter(Mandatory=$true)][string]$Hash,
    [Parameter(Mandatory=$true)][string]$UserSid
)
$ErrorActionPreference='Stop'
# Elevated: the app cannot read this window. Keep the reason for a failure.
trap {
    try {Add-Content -LiteralPath (Join-Path $env:ProgramData 'FonoAudio\install.log') -Value ((Get-Date -Format s) + ' ' + $_ + ' @ ' + $_.InvocationInfo.ScriptLineNumber)} catch {}
    exit 1
}
$root=Split-Path -Parent $PSScriptRoot
$src=Join-Path $PSScriptRoot 'FonoDirect.dll'
if (!(Test-Path -LiteralPath $src)) {$src=Join-Path $root 'target\effect-check\FonoDirect.dll'}
$dest='C:\Program Files\EqualizerAPO\VSTPlugins\FonoDirect-' + $Hash.Substring(0,8) + '.dll'
$dir='C:\ProgramData\FonoAudio'
if ($Hash -notmatch '^[0-9A-F]{64}$' -or $Hash -ne (Get-FileHash -LiteralPath $src).Hash) {throw 'Plug-in changed'}
if ($UserSid -notmatch '^S-1-(5-21|12-1)-(\d+-){3}\d+$') {throw 'Invalid Windows user'}
if (!(Test-Path -LiteralPath 'C:\Program Files\EqualizerAPO\DeviceSelector.exe')) {throw 'Equalizer APO missing'}
$bus=Join-Path $dir 'clips-v1.dat'
# An interrupted setup can leave the folder without the buffer.
$update=Test-Path -LiteralPath $bus
if (!(Test-Path -LiteralPath $dir)) {New-Item -ItemType Directory -Path $dir | Out-Null}
if ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Invalid data directory'}
if ($update) {
    # Update: keep the existing shared buffer and its permissions.
    $item=Get-Item -LiteralPath $bus
    if ($item.Length -ne 65600 -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {throw 'Invalid data file'}
} else {
$f=[System.IO.File]::Open($bus,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
try {$f.SetLength(65600)} finally {$f.Dispose()}
# Only the audio engine and this user can read/write the fixed-size data file.
# There is no write grant to the plug-in or the plug-in directory.
$acl=Get-Acl -LiteralPath $bus
$acl.SetAccessRuleProtection($true,$false)
foreach($sid in @('S-1-5-18','S-1-5-32-544','S-1-5-19',$UserSid)){
    $rights=if($sid -in @('S-1-5-18','S-1-5-32-544')){'FullControl'}else{'Read, Write, Synchronize'}
    $identity=[System.Security.Principal.SecurityIdentifier]::new($sid)
    $acl.AddAccessRule([System.Security.AccessControl.FileSystemAccessRule]::new($identity,$rights,'Allow'))
}
Set-Acl -LiteralPath $bus -AclObject $acl
}
if ((Test-Path -LiteralPath $dest) -and (Get-FileHash -LiteralPath $dest).Hash -eq $Hash) {exit 0}
$staged=Join-Path $dir 'FonoDirect.tmp'
if (Test-Path -LiteralPath $staged) {Remove-Item -LiteralPath $staged -Force}
[IO.File]::Copy($src,$staged,$false)
if ((Get-FileHash -LiteralPath $staged).Hash -ne $Hash) {throw 'Plug-in copy failed'}
[IO.File]::Copy($staged,$dest,$true)
if ((Get-FileHash -LiteralPath $dest).Hash -ne $Hash) {throw 'Plug-in copy failed'}
Remove-Item -LiteralPath $staged
