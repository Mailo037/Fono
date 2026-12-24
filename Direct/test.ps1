# Checks the setup scripts on copies. Never touches the real Equalizer APO.
$ErrorActionPreference='Stop'
$root=Join-Path ([IO.Path]::GetTempPath()) ('fono-setup-test-' + [Guid]::NewGuid().ToString('N'))
$shell="$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
# Windows PowerShell must not see the modules of PowerShell 7.
$modules=$env:PSModulePath
$env:PSModulePath=[Environment]::GetEnvironmentVariable('PSModulePath','Machine')
function Assert($ok, $text) {if (!$ok) {throw "Failed: $text"}; Write-Host "ok  $text"}
try {
    New-Item -ItemType Directory -Path "$root\config","$root\VSTPlugins" | Out-Null
    Set-Content -LiteralPath "$root\VSTPlugins\FonoDirect.dll" -Value 'x'
    $script="$root\configure.ps1"
    $text=[IO.File]::ReadAllText("$PSScriptRoot\configure.ps1").Replace('C:\Program Files\EqualizerAPO',$root)
    # Without devices, so the result does not depend on this computer.
    $text=$text.Replace('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture','HKCU:\Environment')
    [IO.File]::WriteAllText($script,$text,[Text.UTF8Encoding]::new($true))
    $config="$root\config\config.txt"
    function Configure($content, $policy='Bypass') {
        [IO.File]::WriteAllText($config,$content)
        $old=$ErrorActionPreference; $ErrorActionPreference='Continue'
        & $shell -NoProfile -NonInteractive -ExecutionPolicy $policy -File $script 2>&1 | Out-Null
        $ErrorActionPreference=$old
        $LASTEXITCODE
    }
    $include='Include: Fono-Direct.txt'
    $factory="Preamp: -6 dB`r`nInclude: example.txt`r`nGraphicEQ: 25 0; 40 0; 63 0; 16000 0"
    Assert ((Configure '') -eq 0 -and [IO.File]::ReadAllText($config).Trim() -eq $include) 'empty config.txt'
    Assert ((Configure $factory) -eq 0) 'config.txt of a fresh installation'
    Assert ([IO.File]::ReadAllText($config).Trim() -eq "Stage: post-mix`r`n$factory`r`n$include") 'playback keeps the example'
    $first=[IO.File]::ReadAllText($config)
    Assert ((Configure $first) -eq 0 -and [IO.File]::ReadAllText($config) -eq $first) 'second run changes nothing'
    $own="Preamp: -3 dB`r`nFilter 1: ON PK Fc 50 Hz Gain -3 dB Q 10"
    Assert ((Configure $own) -ne 0 -and [IO.File]::ReadAllText($config) -eq $own) 'custom filters stay untouched'
    $added="$own`r`n$include`r`n"
    Assert ((Configure $added) -eq 0 -and [IO.File]::ReadAllText($config) -eq $added) 'custom filters with the added line'
    $tuned=$factory.Replace('40 0','40 3')
    Assert ((Configure $tuned) -ne 0 -and [IO.File]::ReadAllText($config) -eq $tuned) 'adjusted equalizer stays untouched'
    # Every start of a script must work on a Windows that blocks scripts by default.
    Assert ((Configure '' 'Restricted') -ne 0) 'Windows blocks scripts by default'
    Assert ([IO.File]::ReadAllText("$PSScriptRoot\setup.ps1").Contains("-ExecutionPolicy Bypass -File")) 'elevated part starts anyway'
    Assert ([IO.File]::ReadAllText("$PSScriptRoot\..\src\ui.rs").Contains('"-ExecutionPolicy", "Bypass", "-File"')) 'app starts the setup anyway'
} finally {
    $env:PSModulePath=$modules
    if (Test-Path -LiteralPath $root) {Remove-Item -LiteralPath $root -Recurse -Force}
}
# The blocked script above leaves its exit code behind. CI would take it for a failure.
$global:LASTEXITCODE=0
