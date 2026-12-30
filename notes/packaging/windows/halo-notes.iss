#ifndef AppVersion
  #define AppVersion "0.2.16"
#endif
#ifndef AppSource
  #define AppSource "..\..\target\dist"
#endif
; What an install registers beyond its files ([Registry], [Icons], the PATH, the uninstaller), written to
; {app}\registration. Bump it when that changes: the in-app update swaps files in only between installs
; that agree on it (src/update.rs, Windows), and runs this installer otherwise.
#define Registration "1"

[Setup]
AppId={{59DC98EE-A136-40C9-A7BD-EB0CC50E37C2}
AppName=Halo notes
AppVersion={#AppVersion}
AppPublisher=Halo notes
AppPublisherURL=https://github.com/andritianaa/halo
; Halo notes before 0.2.1 (the app was Halo.md): an earlier install keeps its folder (UsePreviousAppDir).
DefaultDirName={localappdata}\Programs\Halo notes
DisableDirPage=no
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\..\dist\windows
OutputBaseFilename=halo-notes-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\branding\app-icon.ico
UninstallDisplayIcon={app}\halo_notes.exe
WizardStyle=modern light
WizardSmallImageFile=wizard-logo.bmp
WizardSmallImageBackColor=$FFFFFF
WizardImageStretch=no
WizardSizePercent=105,105
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
; /STAGE=1 (the in-app update, src/update.rs): only the files, unpacked into /DIR= ahead of the restart, which
; then moves them into place; nothing registered, no uninstaller, no shortcuts, the PATH left alone.
Uninstallable=not IsStage
CreateUninstallRegKey=not IsStage
ChangesAssociations=not IsStage
; The halo-note-cli command on the user's PATH (task addtopath): running programs hear of it.
ChangesEnvironment=not IsStage
SetupLogging=yes
#ifdef Signed
SignTool=halonotes
SignedUninstaller=yes
SignedUninstallerDir={#AppSource}
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
SelectDirLabel3=Choose an install folder. Your notes are stored separately.
SelectTasksLabel2=Make Halo notes easier to reach.
FinishedLabel=Halo notes is ready. A calm place for your notes.

[Tasks]
Name: "startmenu"; Description: "Create a Start Menu shortcut"
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "contextmenu"; Description: "Add ""Open with Halo notes"" to the folder context menu"
Name: "addtopath"; Description: "Add the halo-note-cli command to PATH (for the terminal and AI agents)"

[Files]
Source: "{#AppSource}\halo_notes.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppSource}\halo-note-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppSource}\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppSource}\vcruntime140_1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"
Source: "..\..\THIRD_PARTY.md"; DestDir: "{app}"

; The shortcuts were named Halo notes before 0.2.1.
[InstallDelete]
Type: files; Name: "{userprograms}\Halo.md.lnk"; Check: not IsStage
Type: files; Name: "{userdesktop}\Halo.md.lnk"; Check: not IsStage
Type: files; Name: "{userprograms}\Halo notes.lnk"; Tasks: not startmenu; Check: not IsStage

[UninstallDelete]
Type: files; Name: "{app}\registration"
; An in-app update's old files, when a copy still running kept them from going.
Type: filesandordirs; Name: "{app}\.update-old-*"

[Icons]
Name: "{userprograms}\Halo notes"; Filename: "{app}\halo_notes.exe"; WorkingDir: "{app}"; Tasks: startmenu; Check: not IsStage
Name: "{userdesktop}\Halo notes"; Filename: "{app}\halo_notes.exe"; WorkingDir: "{app}"; Tasks: desktopicon; Check: not IsStage

; "Open with" for Markdown, PDFs, code and text, and folders (not the default app): they are opened in place.
[Registry]
; 设置 › 通用's 登录时启动 Halo notes (src/autostart.rs) writes this; uninstalling takes it away (none: never written here).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Halo notes"; Flags: uninsdeletevalue dontcreatekey; Check: not IsStage
#include "file-types.iss"
; Folders: "Open with Halo notes" in the Explorer's context menu, listed under 本机文件.
Root: HKA; Subkey: "Software\Classes\Directory\shell\HaloNotes"; ValueType: string; ValueName: ""; ValueData: "Open with Halo notes"; Flags: uninsdeletekey; Tasks: contextmenu; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\Directory\shell\HaloNotes"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\halo_notes.exe,0"; Tasks: contextmenu; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\Directory\shell\HaloNotes\command"; ValueType: string; ValueName: ""; ValueData: """{app}\halo_notes.exe"" ""%1"""; Tasks: contextmenu; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\Directory\shell\HaloNotes"; ValueType: none; Flags: deletekey dontcreatekey; Tasks: not contextmenu; Check: not IsStage
; halonotes:// links (`halo-note --cli open`): they only navigate, see crates/core/src/app_url.rs.
Root: HKA; Subkey: "Software\Classes\halonotes"; ValueType: string; ValueName: ""; ValueData: "URL:Halo notes link"; Flags: uninsdeletekey; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\halonotes"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\halonotes\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\halo_notes.exe,0"; Check: not IsStage
Root: HKA; Subkey: "Software\Classes\halonotes\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\halo_notes.exe"" ""%1"""; Check: not IsStage

[Run]
Filename: "{app}\halo_notes.exe"; Description: "Launch Halo notes"; Flags: nowait postinstall skipifsilent; Check: not IsStage
; The in-app updater installs silently with /UPDATE=1 and expects the app back afterwards.
Filename: "{app}\halo_notes.exe"; Flags: nowait; Check: IsUpdate

[Code]
function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;

function IsStage: Boolean;
begin
  Result := ExpandConstant('{param:STAGE|0}') = '1';
end;

// The install folder on the current user's PATH (HKCU\Environment), once however
// often it is installed; taken off again on uninstall, or when the task is unticked.
const EnvKey = 'Environment';

function PathPos(Paths, Dir: String): Integer;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';');
end;

procedure AddToPath(Dir: String);
var Paths: String;
begin
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then Paths := '';
  if PathPos(Paths, Dir) > 0 then exit;
  if (Paths <> '') and (Paths[Length(Paths)] <> ';') then Paths := Paths + ';';
  RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Paths + Dir);
end;

procedure RemoveFromPath(Dir: String);
var Paths: String; At: Integer;
begin
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then exit;
  At := PathPos(Paths, Dir);
  if At = 0 then exit;
  Paths := ';' + Paths + ';';
  Delete(Paths, At, Length(Dir) + 1);
  RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Copy(Paths, 2, Length(Paths) - 2));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then exit;
  SaveStringToFile(ExpandConstant('{app}\registration'), '{#Registration}', False);
  if IsStage then exit;
  if WizardIsTaskSelected('addtopath') then AddToPath(ExpandConstant('{app}')) else RemoveFromPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then RemoveFromPath(ExpandConstant('{app}'));
end;

procedure InitializeWizard;
begin
  WizardForm.Caption := 'Halo notes';
end;
