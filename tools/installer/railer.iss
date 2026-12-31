; Made by tools/build_installer.py, which gives Version, Address, the hash of each archive, and their size once
; extracted. They are extracted by the code below: as [Files] entries, each of their 21,000 files would take
; about a second.

#define Game "..\..\build\railer"

[Setup]
AppId={{7B0E6E0B-3C39-4F0B-9B3E-6B6E5A3D41C7}
AppName=Railer
AppVersion={#Version}
AppVerName=Railer {#Version}
AppPublisher=mariusvn
AppPublisherURL=https://github.com/mariusvn/Railer
AppSupportURL=https://github.com/mariusvn/Railer/issues
VersionInfoVersion={#Version}
; The editor writes routes in the folder of the game: no administrator, and a folder of the player.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Railer
DisableDirPage=no
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\railer.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#Game}\LICENSE.md
InfoBeforeFile=before.txt
WizardStyle=modern dynamic
ArchiveExtraction=enhanced/nopassword
ExtraDiskSpaceRequired={#ExtractedSize}
Compression=lzma2
SolidCompression=yes
OutputDir=..\..\build\release
OutputBaseFilename=Railer-{#Version}-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Game}\*"; Excludes: "\content-packs"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Railer"; Filename: "{app}\railer.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Railer"; Filename: "{app}\railer.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\railer.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,Railer}"; Flags: nowait postinstall skipifsilent

; Not the routes made in the editor.
[UninstallDelete]
Type: filesandordirs; Name: "{app}\content-packs\materials"
Type: filesandordirs; Name: "{app}\content-packs\plants"
Type: filesandordirs; Name: "{app}\content-packs\sounds"
Type: filesandordirs; Name: "{app}\content-packs\structures"
Type: filesandordirs; Name: "{app}\content-packs\vehicles"
Type: filesandordirs; Name: "{app}\content-packs\routes\avignon_narbonne"
Type: dirifempty; Name: "{app}\content-packs\routes"
Type: dirifempty; Name: "{app}\content-packs"
Type: dirifempty; Name: "{app}"

[Code]
var
  DownloadPage: TDownloadWizardPage;
  ExtractionPage: TExtractionWizardPage;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage('Downloading Railer', 'About 2 GB, from GitHub.', nil);
  DownloadPage.ShowBaseNameInsteadOfUrl := True;
  ExtractionPage := CreateExtractionPage('Installing Railer', 'The line, the trains and the sounds.', nil);
  ExtractionPage.ShowArchiveInsteadOfFile := True;
end;

procedure DownloadContent;
begin
  DownloadPage.Clear;
  DownloadPage.Add('{#Address}/railer-{#Version}-line.7z', 'line.7z', '{#lineHash}');
  DownloadPage.Add('{#Address}/railer-{#Version}-structures.7z', 'structures.7z', '{#structuresHash}');
  DownloadPage.Add('{#Address}/railer-{#Version}-trains.7z', 'trains.7z', '{#trainsHash}');
  DownloadPage.Show;
  try
    DownloadPage.Download;
  finally
    DownloadPage.Hide;
  end;
end;

procedure ExtractContent;
begin
  ExtractionPage.Clear;
  ExtractionPage.Add(ExpandConstant('{tmp}\line.7z'), ExpandConstant('{app}'), True);
  ExtractionPage.Add(ExpandConstant('{tmp}\structures.7z'), ExpandConstant('{app}'), True);
  ExtractionPage.Add(ExpandConstant('{tmp}\trains.7z'), ExpandConstant('{app}'), True);
  ExtractionPage.Show;
  try
    ExtractionPage.Extract;
  finally
    ExtractionPage.Hide;
  end;
end;

{ Before the program itself, so that a game without its content is never installed. }
function NextButtonClick(CurPageID: Integer): Boolean;
var
  Content: String;
  HadContent: Boolean;
begin
  Result := True;
  if CurPageID <> wpReady then
    Exit;
  Content := ExpandConstant('{app}\content-packs');
  HadContent := DirExists(Content);
  try
    DownloadContent;
    ExtractContent;
  except
    Result := False;
    if not (DownloadPage.AbortedByUser or ExtractionPage.AbortedByUser) then
      SuppressibleMsgBox('The game could not be downloaded or installed. Try again.' + #13#10#13#10
        + GetExceptionMessage, mbCriticalError, MB_OK, IDOK);
    if not HadContent then
      DelTree(Content, True, True, True);
  end;
end;
