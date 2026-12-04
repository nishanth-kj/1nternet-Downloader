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
; Never change the AppId: later versions find and replace the installed one by it.
AppId={{ED7FB179-76EB-4DAF-963F-77B67FCD5848}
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
