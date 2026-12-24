param(
    [Parameter(Mandatory=$true)][string]$Microphone,
    [switch]$CheckOnly
)
# Started only from the user's setup button. Never elevate the desktop app.
$ErrorActionPreference='Stop'
# Started from PowerShell 7 the module path points to its modules. Use the
# Windows PowerShell 5.1 defaults so Get-FileHash and friends load.
$env:PSModulePath = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'WindowsPowerShell\Modules') + ';' + [Environment]::GetEnvironmentVariable('PSModulePath','Machine')
$log=Join-Path $env:TEMP 'fono-setup.log'
function Write-Log($text) {try {Add-Content -LiteralPath $log -Value ((Get-Date -Format s) + ' ' + $text)} catch {}}
trap {Write-Log ('Error: ' + $_ + ' @ ' + $_.InvocationInfo.ScriptLineNumber); exit 1}
$hash='67370EF50FF2722570F2574A272A3675FE6427292BE8EA9A3D2F096433F34349'
if ($Microphone -notmatch '^wasapi:\{0\.0\.1\.00000000\}\.(\{[0-9a-f-]{36}\})$') {throw 'Not a microphone'}
$guid=[Guid]::ParseExact($Matches[1],'B').ToString('B')
$device="HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture\$guid"
if ((Get-ItemProperty -LiteralPath $device).DeviceState -ne 1) {throw 'Microphone not active'}
$properties=Get-ItemProperty -LiteralPath (Join-Path $device 'Properties')
$name=$properties.'{a45c254e-df1c-4efd-8020-67d146a850e0},2' + ' ' + $properties.'{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
if ($name -match 'virtual|voicemod|steam streaming|vb-audio|stereo ?mix|loopback|voicemeeter') {throw 'Physical microphone required'}
$selector='C:\Program Files\EqualizerAPO\DeviceSelector.exe'
$library='FonoDirect-' + $hash.Substring(0,8) + '.dll'
$plugin=Join-Path 'C:\Program Files\EqualizerAPO\VSTPlugins' $library
$data='C:\ProgramData\FonoAudio\clips-v1.dat'
if (!(Test-Path -LiteralPath $selector)) {exit 10}
$src=Join-Path $PSScriptRoot 'FonoDirect.dll'
if (!(Test-Path -LiteralPath $src)) {$src=Join-Path (Split-Path -Parent $PSScriptRoot) 'target\effect-check\FonoDirect.dll'}
if ((Get-FileHash -LiteralPath $src).Hash -ne $hash) {exit 11}
try {& "$PSScriptRoot\configure.ps1" -Library $library -CheckOnly | Out-Null} catch {
    if ("$_" -notlike 'config.txt has custom settings*') {throw}
    Write-Log $_
    exit 15
}
if ($CheckOnly) {Write-Output "Checked: $name $guid, SHA-256 $hash"; return}
if (!(Test-Path -LiteralPath $plugin) -or !(Test-Path -LiteralPath $data)) {
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    # Windows blocks scripts by default. The elevated shell inherits nothing from this one.
    $argsList='-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + $PSScriptRoot + '\install.ps1" -UserSid ' + $sid + ' -Hash ' + $hash
    try {
        $p=Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Verb RunAs -WindowStyle Hidden -ArgumentList $argsList -Wait -PassThru
    } catch {Write-Log ('Admin prompt: ' + $_); exit 12}
    if ($p.ExitCode -ne 0) {Write-Log "install.ps1 Exit $($p.ExitCode). Reason in $env:ProgramData\FonoAudio\install.log"; exit 13}
}
if ((Get-FileHash -LiteralPath $plugin).Hash -ne $hash -or (Get-Item -LiteralPath $data).Length -ne 65600) {Write-Log 'Effect or buffer wrong after installation'; exit 13}
& "$PSScriptRoot\configure.ps1" -Library $library
$registered="HKLM:\SOFTWARE\EqualizerAPO\Child APOs\$guid"
if (!(Test-Path -LiteralPath $registered)) {
    $dialog=Get-Process -Name DeviceSelector -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$dialog) {
        # Interactive device picker. Do not select any devices or approve a restart.
        # Equalizer APO 1.4.2 adds the relative "qt" directory at startup.
        # Use the installed directory, independent of Fono's working folder.
        try {
            $dialog=Start-Process -FilePath $selector -WorkingDirectory (Split-Path -Parent $selector) -Verb RunAs -WindowStyle Normal -PassThru
        } catch {exit 12}
    }
    (New-Object -ComObject WScript.Shell).AppActivate([int]$dialog.Id) | Out-Null
    # Query the PID instead of opening a wait handle to an elevated process.
    $timeout=[Diagnostics.Stopwatch]::StartNew()
    while (Get-Process -Id $dialog.Id -ErrorAction SilentlyContinue) {
        if ($timeout.Elapsed.TotalSeconds -gt 300) {exit 14}
        Start-Sleep -Milliseconds 750
    }
    if (!(Test-Path -LiteralPath $registered)) {exit 14}
    & "$PSScriptRoot\configure.ps1" -Library $library
}
exit 0
