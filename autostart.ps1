param([switch]$Disable)
$ErrorActionPreference = 'Stop'
$program = Join-Path $env:LOCALAPPDATA 'Programs\Fono\Fono.exe'
$link = Join-Path ([Environment]::GetFolderPath('Startup')) 'Fono.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
if ((Test-Path -LiteralPath $link) -and $shortcut.TargetPath -ne $program -and $shortcut.TargetPath -ne (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Fono\Fono.exe')) {
    throw "Eine andere Verknüpfung belegt $link."
}
if ($Disable) {
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link }
    return
}
if (!(Test-Path -LiteralPath $program -PathType Leaf)) { throw "Fono fehlt in $program." }
$shortcut.TargetPath = $program
$shortcut.Arguments = '--startup'
$shortcut.WorkingDirectory = Split-Path -Parent $program
$shortcut.Description = 'Fono bei der Windows-Anmeldung minimiert starten'
$shortcut.IconLocation = "$program,0"
$shortcut.WindowStyle = 7
$shortcut.Save()
$check = $shell.CreateShortcut($link)
if ($check.TargetPath -ne $program -or $check.Arguments -ne '--startup') {
    throw 'Die Autostart-Verknüpfung konnte nicht geprüft werden.'
}
$check | Select-Object FullName, TargetPath, Arguments, WindowStyle
