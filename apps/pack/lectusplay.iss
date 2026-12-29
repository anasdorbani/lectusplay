; The installer for Windows: for the person who runs it, without an administrator. apps/pack/windows.sh sets LP_VERSION, LP_APP (the built app) and LP_OUT.
#define Version GetEnv("LP_VERSION")
#define App GetEnv("LP_APP")
#if Version == "" || App == ""
  #error Run apps/pack/windows.sh
#endif

[Setup]
; Never change this: Windows knows by it that a newer version belongs to the one it has.
AppId={{5A0E9A6C-6C0B-4B53-9B2A-6E7E1F0C3D71}
AppName=LectusPlay
AppVersion={#Version}
AppVerName=LectusPlay {#Version}
AppPublisher=LectusPlay
AppPublisherURL=https://github.com/anasdorbani/lectusplay
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\LectusPlay
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DefaultGroupName=LectusPlay
UninstallDisplayName=LectusPlay
UninstallDisplayIcon={app}\lectusplay.exe
SetupIconFile=..\lectusplay\windows\runner\resources\app_icon.ico
OutputDir={#GetEnv("LP_OUT")}
OutputBaseFilename=LectusPlay-Windows
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; An update started from the app: the app is closed, its files are replaced, and it opens again.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "pt"; MessagesFile: "compiler:Languages\Portuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; What an older version had and this one does not.
Type: filesandordirs; Name: "{app}\data"
Type: files; Name: "{app}\*.dll"

[Files]
Source: "{#App}\*"; DestDir: "{app}"; Excludes: "*.pdb,*.lib,*.exp"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\LectusPlay"; Filename: "{app}\lectusplay.exe"
Name: "{autodesktop}\LectusPlay"; Filename: "{app}\lectusplay.exe"; Tasks: desktopicon

[Registry]
; lectusplay:// links, for this person only.
Root: HKCU; Subkey: "Software\Classes\lectusplay"; ValueType: string; ValueName: ""; ValueData: "URL:LectusPlay"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\lectusplay"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\lectusplay\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\lectusplay.exe,0"
Root: HKCU; Subkey: "Software\Classes\lectusplay\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\lectusplay.exe"" ""%1"""

[Run]
Filename: "{app}\lectusplay.exe"; Description: "{cm:LaunchProgram,LectusPlay}"; Flags: nowait postinstall skipifsilent
