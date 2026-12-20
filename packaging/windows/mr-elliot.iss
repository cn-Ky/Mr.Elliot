; Inno Setup betiği — Mr. Elliot kurulum sihirbazı.
; Kullanıcı bazlı kurulum (yönetici gerekmez) → kendi kendini güncelleyebilir.
; Derleme: iscc /DMyAppVersion=3.0.0 /DSourceExe=C:\yol\mr-elliot.exe /DOutDir=C:\yol\dist mr-elliot.iss
#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\mr-elliot.exe"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist"
#endif

[Setup]
AppId={{6C1F7B0E-3D52-4B1A-9E57-4D2A0B7C91AE}
AppName=Mr. Elliot
AppVersion={#MyAppVersion}
AppPublisher=Mr. Elliot
DefaultDirName={autopf}\Mr. Elliot
DefaultGroupName=Mr. Elliot
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutDir}
OutputBaseFilename=Mr-Elliot-Setup-{#MyAppVersion}-windows-x86_64
SetupIconFile=..\..\assets\icons\icon.ico
UninstallDisplayIcon={app}\mr-elliot.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Mr. Elliot"; Filename: "{app}\mr-elliot.exe"
Name: "{autodesktop}\Mr. Elliot"; Filename: "{app}\mr-elliot.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\mr-elliot.exe"; Description: "Mr. Elliot'ı başlat"; Flags: nowait postinstall skipifsilent
