; Unsigned Inno Setup script. A signed installer needs a code-signing certificate
; that this repository does not ship. Build it through pack.ps1 (after
; `cargo build --release` in core/), which stages the files and runs iscc.

#define MyAppName "RIDE"
#ifndef SourceDir
  #error Run pack.ps1, which passes /DSourceDir
#endif
; pack.ps1 passes the version from the root .version_<version> file name (/DMyAppVersion=...).
#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif
#define MyAppPublisher "RIDE"
#define MyAppURL "https://github.com/nishanth-kj/Rapid-Internet-Download-Engine"
#define MyAppExeName "ride.exe"

[Setup]
; Keep the legacy AppId so existing 1nternet Downloader installations upgrade in place.
AppId={{8F3C2A91-4D6B-4E7A-9C11-1IDM01000000}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\RIDE
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\target\release
OutputBaseFilename=ride-setup-windows-x64
SetupIconFile=..\..\assets\icons\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; This script does not sign. SignTool= would go here when a cert exists.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Clean up old binary and shortcuts when upgrading an existing 1nternet Downloader install.
Type: files; Name: "{app}\1idm.exe"
Type: files; Name: "{autoprograms}\1nternet Downloader.lnk"
Type: files; Name: "{autodesktop}\1nternet Downloader.lnk"

[Files]
; pack.ps1 passes the folder it staged (/DSourceDir=...): ride.exe, libtorrent, OpenSSL,
; FFmpeg and the Visual C++ runtime.
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\icons\logo.png"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
