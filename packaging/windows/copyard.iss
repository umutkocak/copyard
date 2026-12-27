; Installs Copyard for the current user, without administrator rights.
; package.ps1 compiles this file and passes Version, Binary, Console, Licenses and Output, and
; Words if the list of words shall lie next to the program.

#define Name "Copyard"
; Windows finds the installed copy by this id, for updates and for removal. Never change it.
#define Id "{9DBF41AF-6721-4A4B-8D60-B992EDD581FE}"
#define Repository "https://github.com/umutkocak/copyard"
#define Root SourcePath + "..\.."
; Windows only takes numbers in a file version, so 1.0.0-rc.1 becomes 1.0.0.
#define Dash Pos("-", Version)
#define FileVersion Dash > 0 ? Copy(Version, 1, Dash - 1) : Version

[Setup]
AppId={{#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name}
AppPublisher=Umut Koçak
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases
VersionInfoVersion={#FileVersion}
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\{#Name}
OutputDir={#Output}
OutputBaseFilename=Copyard-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
SetupMutex={#Name}Setup
; Copyard itself is asked to end. This is for what else holds a file, such as "copyard mcp",
; which AI assistants keep running.
CloseApplications=force
RestartApplications=no
ChangesEnvironment=yes
UninstallDisplayName={#Name}
UninstallDisplayIcon={app}\copyard.exe
; Everything is asked on the first page.
DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ShowLanguageDialog=no
; The colors of the settings of Copyard, and the pocket of its logo in the corner.
SetupIconFile={#Root}\crates\copyard\assets\app\copyard.ico
WizardStyle=modern dynamic windows11 hidebevels
WizardBackColor=#F4F6F9
WizardBackColorDynamicDark=#181B20
WizardBackImageFile={#SourcePath}images\pocket-596.png,{#SourcePath}images\pocket-994.png,{#SourcePath}images\pocket-1272.png
WizardBackImageFileDynamicDark={#SourcePath}images\pocket-596.png,{#SourcePath}images\pocket-994.png,{#SourcePath}images\pocket-1272.png
WizardImageFile=
WizardSmallImageFile=

; Windows says which one. Only what is asked on the first page matters, and there is no page to choose.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl,languages\en.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl,languages\de.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl,languages\es.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl,languages\fr.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl,languages\pt-BR.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl,languages\tr.isl"
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl,languages\zh-CN.isl"

[Files]
Source: "{#Binary}"; DestDir: "{app}"; DestName: "copyard.exe"; Flags: ignoreversion
; Someone who types copyard in a terminal starts this one, because .com comes before .exe.
Source: "{#Console}"; DestDir: "{app}"; DestName: "copyard.com"; Flags: ignoreversion
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#Licenses}"; DestDir: "{app}"; DestName: "THIRD-PARTY-LICENSES.txt"; Flags: ignoreversion
#ifdef Words
Source: "{#Words}"; DestDir: "{app}"; DestName: "copyard-words.bin"; Flags: ignoreversion
Source: "{#Root}\tools\word-vectors\NOTICE"; DestDir: "{app}"; DestName: "copyard-words-NOTICE.txt"; Flags: ignoreversion
#endif

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\copyard.exe"

[Run]
Filename: "{app}\copyard.exe"; Description: "{cm:OpenCopyard}"; Flags: nowait postinstall skipifsilent
; Copyard itself started this installer and wants to be back, and to say what has changed.
Filename: "{app}\copyard.exe"; Parameters: "--updated"; Flags: nowait; Check: ShowsUpdate
; Another program updates Copyard, such as winget. Without this, nothing would be recorded any more.
Filename: "{app}\copyard.exe"; Parameters: "--background"; Flags: nowait; Check: GoesOn

[Registry]
; What was chosen here and Copyard has to know. See setup.rs in copyard-platform.
Root: HKCU; Subkey: "Software\{#Name}"; Flags: uninsdeletekey dontcreatekey

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}_is1';
  EnvironmentKey = 'Environment';
  { Copyard writes the first value when "launch at login" is turned on. Windows writes the
    second one when that is changed in Task Manager. }
  LoginKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';

  { Where the text begins, to the right of the pocket. }
  TextLeft = 246;
  Margin = 34;

var
  LoginBox, UpdateBox, TerminalBox: TNewCheckBox;
  FolderHeading, FolderLabel: TNewStaticText;
  FolderButton: TNewButton;
  { The version that was on this computer before, or nothing. }
  LastVersion: String;
  WasRunning: Boolean;

function DwmSetWindowAttribute(Window: HWND; Attribute: DWORD; var Value: DWORD; Size: DWORD): Longint;
  external 'DwmSetWindowAttribute@dwmapi.dll stdcall delayload';

function IsUpdate: Boolean;
begin
  Result := LastVersion <> '';
end;

function IsOlder: Boolean;
var
  This, Last: Int64;
begin
  Result := StrToVersion('{#FileVersion}', This) and StrToVersion(LastVersion, Last) and
    (ComparePackedVersion(This, Last) < 0);
end;

{ Versions before 0.2.0 cannot update on their own. }
function OffersUpdates: Boolean;
var
  Last, First: Int64;
begin
  Result := not IsUpdate or (StrToVersion(LastVersion, Last) and StrToVersion('0.2.0', First) and
    (ComparePackedVersion(Last, First) < 0));
end;

{ Where the program is or goes. The constant is not known yet on the first page. }
function Folder: String;
begin
  if IsUninstaller then
    Result := ExpandConstant('{app}')
  else
    Result := WizardDirValue;
end;

{ --- Starting at login --- }

function IsStartedAtLogin: Boolean;
begin
  Result := RegValueExists(HKCU, LoginKey, '{#Name}');
end;

procedure StartAtLogin(Wanted: Boolean);
begin
  if Wanted = IsStartedAtLogin then
    Exit;
  RegDeleteValue(HKCU, ApprovedKey, '{#Name}');
  if Wanted then
    RegWriteStringValue(HKCU, LoginKey, '{#Name}', '"' + Folder + '\copyard.exe" --background')
  else
    RegDeleteValue(HKCU, LoginKey, '{#Name}');
end;

{ Leaves the entry alone if it belongs to a portable copy. }
procedure ForgetLogin;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, LoginKey, '{#Name}', Command) and
    (Pos(Lowercase('"' + Folder + '\'), Lowercase(Command)) = 1) then
  begin
    RegDeleteValue(HKCU, LoginKey, '{#Name}');
    RegDeleteValue(HKCU, ApprovedKey, '{#Name}');
  end;
end;

{ --- Finding "copyard" in a terminal --- }

{ Takes the first entry off a list like the one in PATH. }
function TakeEntry(var List: String): String;
var
  Semicolon: Integer;
begin
  Semicolon := Pos(';', List);
  if Semicolon = 0 then
    Semicolon := Length(List) + 1;
  Result := Copy(List, 1, Semicolon - 1);
  Delete(List, 1, Semicolon);
end;

function IsFolder(Entry: String): Boolean;
begin
  Result := CompareText(RemoveBackslashUnlessRoot(Trim(Entry)), Folder) = 0;
end;

function IsOnPath: Boolean;
var
  List: String;
begin
  Result := False;
  if RegQueryStringValue(HKCU, EnvironmentKey, 'Path', List) then
    while (List <> '') and not Result do
      Result := IsFolder(TakeEntry(List));
end;

{ Everything else in PATH stays as it is, letter by letter. Some lists end with a semicolon. }
procedure PutOnPath(Wanted: Boolean);
var
  List, Kept, Entry, Ending: String;
begin
  if Wanted = IsOnPath then
    Exit;
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', List) then
    List := '';
  if (List <> '') and (Copy(List, Length(List), 1) = ';') then
  begin
    Ending := ';';
    Delete(List, Length(List), 1);
  end;
  if Wanted then
  begin
    if List <> '' then
      Kept := List + ';';
    Kept := Kept + Folder + Ending;
  end
  else
  begin
    { With one semicolon in front of every entry, and the first one taken off at the end. }
    while List <> '' do
    begin
      Entry := TakeEntry(List);
      if not IsFolder(Entry) then
        Kept := Kept + ';' + Entry;
    end;
    Delete(Kept, 1, 1);
    if Kept <> '' then
      Kept := Kept + Ending;
  end;
  RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Kept);
end;

{ --- The copy that is running --- }

{ How many programs run from the folder of Copyard. Ends them if that is wanted. Portable
  copies in other folders are not counted. }
function CountRunning(Ends: Boolean): Integer;
var
  Locator, Service, Processes: Variant;
  Path: String;
  I: Integer;
begin
  Path := Folder;
  StringChangeEx(Path, '\', '\\', True);
  Locator := CreateOleObject('WbemScripting.SWbemLocator');
  Service := Locator.ConnectServer('.', 'root\CIMV2');
  Processes := Service.ExecQuery('SELECT * FROM Win32_Process WHERE ExecutablePath = "' +
    Path + '\\copyard.exe" OR ExecutablePath = "' + Path + '\\copyard.com"');
  Result := Processes.Count;
  if Ends then
    for I := 0 to Result - 1 do
      Processes.ItemIndex(I).Terminate;
end;

function IsRunning: Boolean;
begin
  try
    Result := CountRunning(False) > 0;
  except
    Log('Nobody knows whether Copyard is running: ' + GetExceptionMessage);
    Result := False;
  end;
end;

{ Asks the running Copyard to end, so that it can save everything. Messenger is a copy of
  Copyard that takes the message there and waits until the other one is gone. }
procedure EndCopyard(Messenger: String);
var
  Code, Attempt: Integer;
begin
  if not Exec(Messenger, 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    Log('Copyard did not end when it was asked to.');
  try
    { Windows cannot replace or delete a program that is running. }
    for Attempt := 1 to 20 do
    begin
      if CountRunning(Attempt > 4) = 0 then
        Exit;
      Sleep(250);
    end;
  except
    Log('Copyard could not be ended: ' + GetExceptionMessage);
  end;
end;

{ A portable copy that uses the same clips has to end too, or it would be there instead of the
  new one. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  WasRunning := IsRunning;
  ExtractTemporaryFile('copyard.exe');
  EndCopyard(ExpandConstant('{tmp}\copyard.exe'));
  Result := '';
end;

function HasParameter(Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

function ShowsUpdate: Boolean;
begin
  Result := HasParameter('/STARTAGAIN');
end;

function GoesOn: Boolean;
begin
  { Copyard has started this one while nobody looked. }
  Result := HasParameter('/STARTUNSEEN') or (WizardSilent and WasRunning and not ShowsUpdate);
end;

{ --- The pages --- }

procedure Place(Control: TControl; Top, Height: Integer);
begin
  Control.SetBounds(ScaleX(TextLeft), ScaleY(Top),
    WizardForm.ClientWidth - ScaleX(TextLeft + Margin), ScaleY(Height));
end;

procedure MakeHeading(Heading: TNewStaticText);
begin
  Heading.Font.Name := 'Segoe UI Semibold';
  Heading.Font.Style := [];
  Heading.Font.Size := 20;
end;

function AddBox(Caption: String; Top: Integer; IsChecked: Boolean): TNewCheckBox;
begin
  Result := TNewCheckBox.Create(WizardForm);
  Result.Parent := WizardForm.WelcomePage;
  Result.Caption := Caption;
  Result.Checked := IsChecked;
  Place(Result, Top, 20);
end;

procedure ShowFolder;
begin
  FolderLabel.Caption := MinimizePathName(Folder, FolderLabel.Font, FolderLabel.Width);
  FolderLabel.Hint := Folder;
end;

procedure ChooseFolder(Sender: TObject);
var
  Chosen: String;
begin
  Chosen := Folder;
  if BrowseForFolder(CustomMessage('ChooseFolder'), Chosen, True) then
  begin
    if CompareText(ExtractFileName(Chosen), '{#Name}') <> 0 then
      Chosen := AddBackslash(Chosen) + '{#Name}';
    WizardForm.DirEdit.Text := Chosen;
    ShowFolder;
  end;
end;

function Welcome: String;
begin
  if not IsUpdate then
    Result := CustomMessage('WelcomeNew')
  else if IsOlder then
    Result := FmtMessage(CustomMessage('WelcomeOlder'), [LastVersion])
  else if LastVersion = '{#Version}' then
    Result := CustomMessage('WelcomeSame')
  else
    Result := FmtMessage(CustomMessage('WelcomeUpdate'), [LastVersion]);
end;

procedure InitializeWizard;
var
  Dark: Boolean;
  Next: Integer;
  Color: DWORD;
begin
  if not RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', LastVersion) then
    LastVersion := '';
  Dark := IsDarkInstallMode;
  { The bar with the title gets the color of the window, from Windows 11 on. }
  if Dark then Color := $201B18 else Color := $F9F6F4;
  try
    DwmSetWindowAttribute(WizardForm.Handle, 35, Color, 4);
  except
  end;

  MakeHeading(WizardForm.WelcomeLabel1);
  WizardForm.WelcomeLabel1.Caption := '{#Name} {#Version}';
  Place(WizardForm.WelcomeLabel1, 58, 38);
  WizardForm.WelcomeLabel2.Caption := Welcome;
  Place(WizardForm.WelcomeLabel2, 100, 60);

  LoginBox := AddBox(CustomMessage('StartAtLogin'), 176,
    IsStartedAtLogin or not (IsUpdate or WizardSilent));
  { Someone who has the switch in the settings already has made up their mind there. }
  UpdateBox := AddBox(CustomMessage('UpdateByItself'), 204, OffersUpdates);
  UpdateBox.Visible := OffersUpdates;
  if OffersUpdates then Next := 232 else Next := 204;
  TerminalBox := AddBox(CustomMessage('UseInTerminal'), Next, IsOnPath or not IsUpdate);

  FolderHeading := TNewStaticText.Create(WizardForm);
  FolderHeading.Parent := WizardForm.WelcomePage;
  FolderHeading.Caption := CustomMessage('OnlyForYou');
  Place(FolderHeading, 262, 18);
  FolderLabel := TNewStaticText.Create(WizardForm);
  FolderLabel.Parent := WizardForm.WelcomePage;
  FolderLabel.AutoSize := False;
  FolderLabel.ShowHint := True;
  Place(FolderLabel, 282, 18);
  FolderButton := TNewButton.Create(WizardForm);
  FolderButton.Parent := WizardForm.WelcomePage;
  FolderButton.Caption := CustomMessage('Change');
  FolderButton.OnClick := @ChooseFolder;
  Place(FolderButton, 308, 25);
  FolderButton.Width := ScaleX(82);
  { An update goes where the last version is. }
  FolderHeading.Visible := not IsUpdate;
  FolderLabel.Visible := not IsUpdate;
  FolderButton.Visible := not IsUpdate;
  ShowFolder;

  { The pages in between have a heading on top and their content below it. }
  with WizardForm do
  begin
    { In the dark there would be a box with a disc on top of the pocket. }
    WizardBitmapImage.Visible := False;
    WizardBitmapImage2.Visible := False;
    WizardSmallBitmapImage.Visible := False;
    MainPanel.Align := alNone;
    Place(MainPanel, 58, 84);
    MakeHeading(PageNameLabel);
    PageNameLabel.SetBounds(0, 0, MainPanel.Width, ScaleY(38));
    PageDescriptionLabel.SetBounds(0, ScaleY(42), MainPanel.Width, ScaleY(40));
    Place(InnerNotebook, 160, 190);
    StatusLabel.Width := InnerNotebook.Width;
    FilenameLabel.Visible := False;
    ProgressGauge.SetBounds(0, StatusLabel.Top + ScaleY(26), InnerNotebook.Width, ScaleY(6));
    PreparingLabel.Width := InnerNotebook.Width - PreparingLabel.Left;
    PreparingMemo.Width := InnerNotebook.Width - PreparingMemo.Left;
    PreparingYesRadio.Width := InnerNotebook.Width - PreparingYesRadio.Left;
    PreparingNoRadio.Width := InnerNotebook.Width - PreparingNoRadio.Left;
  end;
end;

procedure CurPageChanged(Page: Integer);
begin
  if Page = wpWelcome then
  begin
    if IsUpdate then
      WizardForm.NextButton.Caption := CustomMessage('Update')
    else
      WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
    WizardForm.ActiveControl := WizardForm.NextButton;
  end
  else if Page = wpFinished then
  begin
    MakeHeading(WizardForm.FinishedHeadingLabel);
    WizardForm.FinishedHeadingLabel.Caption := CustomMessage('IsReady');
    Place(WizardForm.FinishedHeadingLabel, 58, 38);
    if IsUpdate then
      WizardForm.FinishedLabel.Caption := CustomMessage('DoneUpdate')
    else
      WizardForm.FinishedLabel.Caption := CustomMessage('DoneNew');
    Place(WizardForm.FinishedLabel, 100, 60);
    Place(WizardForm.RunList, 172, 60);
    { There is nothing to cancel any more. }
    WizardForm.NextButton.Left := WizardForm.CancelButton.Left;
  end;
end;

{ Nothing has happened yet on the first page, so nobody has to confirm that they leave. }
procedure CancelButtonClick(Page: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := Page <> wpWelcome;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then
  begin
    StartAtLogin(LoginBox.Checked);
    PutOnPath(TerminalBox.Checked);
    { Nobody has seen the box in a silent installation. }
    if OffersUpdates and UpdateBox.Checked and not WizardSilent then
      RegWriteStringValue(HKCU, 'Software\{#Name}', 'InstallUpdates', '1');
  end;
end;

{ --- Removal --- }

procedure OfferToDeleteClips;
var
  Clips, Text: String;
  Answers: TArrayOfString;
begin
  Clips := ExpandConstant('{localappdata}\{#Name}');
  if UninstallSilent or not DirExists(Clips) then
    Exit;
  Text := FmtMessage(CustomMessage('WhereClipsAre'), [Clips]);
  Answers := [CustomMessage('Keep'), CustomMessage('Delete')];
  if TaskDialogMsgBox(CustomMessage('KeepClips'), Text, mbConfirmation, MB_YESNO, Answers,
    0) = IDNO then
    DelTree(Clips, True, True, True);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  case Step of
    usUninstall:
      begin
        if IsRunning then
          EndCopyard(ExpandConstant('{app}\copyard.exe'));
        ForgetLogin;
        PutOnPath(False);
      end;
    usPostUninstall:
      OfferToDeleteClips;
  end;
end;
