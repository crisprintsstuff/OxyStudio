#ifndef AppVersion
  #define AppVersion "0.0.5"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\target\x86_64-pc-windows-msvc\dist"
#endif
#define RepoRoot "..\.."
#define Repository "https://github.com/crisprintsstuff/OxyStudio"

[Setup]
AppId={{4D90A069-57FF-4D27-95B7-8E47B2D6CB90}
AppName=OxyStudio
AppVersion={#AppVersion}
AppPublisher=The OxyStudio Contributors
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName=OxyStudio
DefaultDirName={autopf}\OxyStudio
DisableDirPage=no
DefaultGroupName=OxyStudio
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile={#RepoRoot}\packaging\icons\oxystudio.ico
UninstallDisplayIcon={app}\oxystudio.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#RepoRoot}\dist
OutputBaseFilename=OxyStudio-{#AppVersion}-windows-x86_64-setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\oxystudio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\packaging\icons\oxystudio.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE-MIT"; DestDir: "{app}"; DestName: "LICENSE-MIT.txt"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE-APACHE"; DestDir: "{app}"; DestName: "LICENSE-APACHE.txt"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE-FONTS"; DestDir: "{app}"; DestName: "LICENSE-FONTS.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OxyStudio"; Filename: "{app}\oxystudio.exe"; IconFilename: "{app}\oxystudio.ico"; WorkingDir: "{app}"
Name: "{autodesktop}\OxyStudio"; Filename: "{app}\oxystudio.exe"; IconFilename: "{app}\oxystudio.ico"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\oxystudio.exe"; Description: "{cm:LaunchProgram,OxyStudio}"; Flags: nowait postinstall skipifsilent
