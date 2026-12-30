; Installer for the Slop Jamz dashboard, built by build.ps1 with Inno Setup 7 (jrsoftware.org).
; It carries one fixed version, so its size stays the same; the dashboard updates itself afterwards.
; No admin rights: the dashboard has to be able to write to its own folder without them.
#define Name "Slop Jamz Dashboard"
; A test build has its own id, so it leaves a real install alone.
#ifndef Id
  #define Id "SlopJamzDashboard"
#endif

[Setup]
AppId={#Id}
AppName={#Name}
AppVersion={#Version}
AppPublisher=Slop Jamz
AppPublisherURL=https://github.com/Slop-Jamz/slop-jamz-dashboard
VersionInfoVersion={#Version}
VersionInfoDescription={#Name} Setup
PrivilegesRequired=lowest
DefaultDirName={%USERPROFILE}\{#Name}
DisableDirPage=no
DirExistsWarning=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
UsePreviousTasks=no
CloseApplications=no
SetupIconFile=..\assets\icon.ico
WizardStyle=modern dark
WizardSmallImageFile=..\assets\icon.png
; Out of sight; the Uninstall shortcut opens it.
UninstallFilesDir={app}\Uninstaller
UninstallDisplayIcon={app}\Slop-Jamz.exe
OutputDir=..\dist\release
OutputBaseFilename=Slop-Jamz-Setup

[Messages]
SelectDirDesc=Where do you want the {#Name} folder?
SelectDirLabel3=The dashboard, and everything you install with it, goes into this folder.
WizardSelectTasks=Desktop icon
SelectTasksDesc=Would you like one?
SelectTasksLabel2=The dashboard opens by itself when it is installed.

[Tasks]
Name: desktopicon; Description: "Create a &desktop icon"

[Dirs]
; Removed when uninstalling if it is empty, also when it was there before.
Name: "{app}"; Flags: uninsalwaysuninstall

[Files]
; Never replaces a newer version: the dashboard may have updated itself since.
Source: "{#Dashboard}"; DestDir: "{app}"; DestName: "Slop-Jamz.exe"

[InstallDelete]
; From the installers before this one.
Type: files; Name: "{app}\Uninstall.exe"
Type: files; Name: "{app}\unins000.*"

[Icons]
; /desktop=<folder> lets a test leave the real desktop alone.
Name: "{param:desktop|{userdesktop}}\{#Name}"; Filename: "{app}\Slop-Jamz.exe"; WorkingDir: "{app}"; Comment: "Install, open and update everything from Slop Jamz"; Tasks: desktopicon
Name: "{app}\Uninstall"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\Slop-Jamz.exe"; WorkingDir: "{app}"; Flags: nowait

[UninstallDelete]
; Also when it was there before, so not put there by this installer.
Type: files; Name: "{app}\Slop-Jamz.exe"
; Left behind by the dashboard's own updates.
Type: files; Name: "{app}\Slop-Jamz.exe.old"
Type: files; Name: "{app}\Slop-Jamz.exe.new"

[Code]
function DashboardIsOpen(): Boolean;
var S: TFileStream; I: Integer;
begin
  Result := False;
  if not FileExists(ExpandConstant('{app}\Slop-Jamz.exe')) then Exit;
  for I := 1 to 10 do begin { an antivirus scan can hold the file for a moment too }
    try
      S := TFileStream.Create(ExpandConstant('{app}\Slop-Jamz.exe'), fmOpenReadWrite); { a running exe can't be written to }
      S.Free;
      Result := False;
      Exit;
    except
      Result := True;
    end;
    Sleep(300);
  end;
end;

{ False if the user gives up. }
function WaitUntilClosed(): Boolean;
begin
  Result := True;
  while Result and DashboardIsOpen() do
    Result := SuppressibleMsgBox('The dashboard is still open. Close it, then try again.', mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;

{ The folder always gets its own name, also when another one is typed in or picked. }
function NextButtonClick(Page: Integer): Boolean;
var Dir: String;
begin
  Result := True;
  if Page = wpSelectDir then begin
    Dir := RemoveBackslashUnlessRoot(Trim(WizardDirValue));
    if (Dir <> '') and (CompareText(ExtractFileName(Dir), '{#Name}') <> 0) then
      WizardForm.DirEdit.Text := AddBackslash(Dir) + '{#Name}';
  end;
  if Page = wpSelectTasks then Result := WaitUntilClosed();
end;

{ The last page before installing, so its button says so. }
procedure CurPageChanged(Page: Integer);
begin
  if Page = wpSelectTasks then WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ Programs the dashboard installed: every folder in "Slop Jamz" (FOLDER in src/install.rs). }
function CountPrograms(): Integer;
var F: TFindRec;
begin
  Result := 0;
  if FindFirst(ExpandConstant('{app}\Slop Jamz\*'), F) then
  try
    repeat
      if (F.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0) and (Copy(F.Name, 1, 1) <> '.') then Result := Result + 1;
    until not FindNext(F);
  finally
    FindClose(F);
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := WaitUntilClosed();
end;

{ Programs may hold saves: they stay unless asked for, and then go to the Recycle Bin, as the dashboard itself does it. }
procedure RemovePrograms(Dir: String);
var Shell: Variant; I: Integer;
begin
  try
    Shell := CreateOleObject('Shell.Application');
    Shell.NameSpace(10).MoveHere(Dir);
    for I := 1 to 600 do begin
      if not DirExists(Dir) then Exit;
      Sleep(100);
    end;
  except
  end;
  if DirExists(Dir) then MsgBox('Some programs could not be removed. They are still in:' + #13#10 + Dir, mbError, MB_OK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var Dir: String;
begin
  if Step <> usUninstall then Exit;
  Dir := ExpandConstant('{app}\Slop Jamz');
  if not DirExists(Dir) then Exit;
  if CountPrograms() = 0 then begin
    DeleteFile(Dir + '\.catalog.json');
    DeleteFile(Dir + '\.settings.json');
    RemoveDir(Dir); { only if empty }
  end else if SuppressibleMsgBox('Also remove the programs you installed with the dashboard (' + IntToStr(CountPrograms()) + '), including their saves?' + #13#10#13#10 +
      'They go to the Recycle Bin. Choose No to keep them.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    RemovePrograms(Dir);
end;
