[Setup]
AppId={{82F884CB-6FE7-4838-8144-6D204520A1D3}
AppName=Fono
AppVersion={#Version}
AppPublisher=Mailo037
AppPublisherURL=https://github.com/Mailo037/Fono
AppUpdatesURL=https://github.com/Mailo037/Fono/releases
DefaultDirName={localappdata}\Programs\Fono
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\assets\fono.ico
UninstallDisplayIcon={app}\Fono.exe
OutputDir=..\dist
OutputBaseFilename=Fono-{#Version}-Setup-x64
Compression=lzma2
SolidCompression=yes
AppMutex=Local\Fono-Desktop
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "startup"; Description: "{cm:StartupTask}"; Flags: unchecked

[CustomMessages]
german.StartupTask=Fono bei der Anmeldung minimiert starten
english.StartupTask=Start Fono minimized at sign-in

[InstallDelete]
Type: files; Name: "{app}\Anleitung.md"

[Files]
Source: "..\target\package\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\package\Fono.exe"; DestDir: "{app}"; DestName: "Fono.exe"; Flags: ignoreversion
Source: "..\target\package\Direct\FonoDirect.dll"; DestDir: "{app}\Direct"; Flags: ignoreversion
Source: "..\target\package\Direct\setup.ps1"; DestDir: "{app}\Direct"; Flags: ignoreversion
Source: "..\Direct\configure.ps1"; DestDir: "{app}\Direct"; Flags: ignoreversion
Source: "..\Direct\install.ps1"; DestDir: "{app}\Direct"; Flags: ignoreversion
Source: "..\SETUP.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\USAGE.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\TROUBLESHOOTING.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\UPDATES.md"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Fono"; Filename: "{app}\Fono.exe"
Name: "{userdesktop}\Fono"; Filename: "{app}\Fono.exe"; Tasks: desktopicon
Name: "{userstartup}\Fono"; Filename: "{app}\Fono.exe"; Parameters: "--startup"; Tasks: startup; Check: not WizardSilent

[UninstallDelete]
; Fono can create this shortcut itself. Updates run silently and leave the choice in Fono alone.
Type: files; Name: "{userstartup}\Fono.lnk"

[Run]
Filename: "{app}\Fono.exe"; Description: "{cm:LaunchProgram,Fono}"; Flags: nowait postinstall skipifsilent
