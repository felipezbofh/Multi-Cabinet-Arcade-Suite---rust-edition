#ifndef MyAppVersion
  #define MyAppVersion "0.1.2"
#endif

[Setup]
AppId={{8F6C6A4A-3B7F-4D2E-9C1B-5A8E0F2D1C3B}
AppName=Rust Arcade
AppVersion={#MyAppVersion}
AppPublisher=felipezbofh
DefaultDirName={autopf}\Rust Arcade
DefaultGroupName=Rust Arcade
OutputDir=..\..\dist
OutputBaseFilename=rust-arcade-windows-x64-setup
Compression=lzma
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\..\packaging\icons\rust-arcade.ico
UninstallDisplayIcon={app}\rust-arcade.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
Source: "..\..\dist\rust-arcade.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Rust Arcade"; Filename: "{app}\rust-arcade.exe"; IconFilename: "{app}\rust-arcade.exe"
Name: "{autodesktop}\Rust Arcade"; Filename: "{app}\rust-arcade.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\rust-arcade.exe"; Description: "Launch Rust Arcade"; Flags: nowait postinstall skipifsilent
