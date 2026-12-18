#define Title "File Princess"
#define Version "1.0.7"
#define Publisher "youdijiangchen-0721"
#ifdef VerifyOnly
#define ProductId "06AF941B-F85F-4E99-9319-47B363141AFB"
#define Owner "PrincessUpgradeTest.Owner"
#else
#define ProductId "97A7C6A5-66DD-47F3-AE0D-491EE3F47A15"
#define Owner "GlassPet.8659C117.Owner"
#endif
#define Payload ".."
#ifndef BuildDir
#define BuildDir "target"
#endif
[Setup]
AppId={{{#ProductId}}
AppName={#Title}
AppPublisher={#Publisher}
AppPublisherURL=https://github.com/{#Publisher}
VersionInfoCompany={#Publisher}
AppVersion={#Version}
VersionInfoVersion={#Version}.0
VersionInfoProductName={#Title}
VersionInfoDescription=文件搬运姬 · File Princess 安装向导
DefaultDirName={localappdata}\Programs\File Princess
DefaultGroupName={#Title}
DisableProgramGroupPage=yes
DisableDirPage=auto
UsePreviousAppDir=yes
UsePreviousTasks=yes
DirExistsWarning=auto
DisableWelcomePage=no
DisableFinishedPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
WizardStyle=modern
WizardImageFile=wizard.bmp
WizardSmallImageFile=small.bmp
WizardImageStretch=yes
SetupIconFile={#Payload}\assets\pet-clear-v2.ico
UninstallDisplayIcon={app}\assets\pet-clear-v2.ico
UninstallDisplayName={#Title} 文件搬运姬
#ifdef VerifyOnly
OutputDir=..\target\upgrade-test
OutputBaseFilename=Verify107
#else
OutputDir=..\安装包输出
OutputBaseFilename=File_Princess_Setup_{#Version}_x64
#endif
Compression=lzma2/max
SolidCompression=yes
SetupMutex=Local\FilePrincessSetup_{#ProductId}
CloseApplications=no
RestartApplications=no
AllowNetworkDrive=no
ShowLanguageDialog=no

[Languages]
Name: "zh"; MessagesFile: "zh.isl"

[Messages]
ConfirmUninstall=最后确认：彻底卸载 %1 吗？%n%n程序、随附素材及其修改、快捷方式和本程序的注册表设置将被移除。此操作无法撤销。
UninstalledAll=已卸载 %1。感谢你让她在桌面上值班。
WelcomeLabel1=欢迎安装 File Princess
WelcomeLabel2=文件搬运姬要来你的桌面值班了。%n%n当你删除桌面文件时，她会推开小窗，把图标一路抱到回收站。她搬运的是图标副本，不会替你删除文件。%n%n建议创建桌面角色快捷方式，那是她出发和回家的窗口。
SelectTasksDesc=设置桌面入口和启动方式
SelectTasksLabel2=选择你需要的选项，然后点击“下一步”。安装后可以在系统托盘找到她。
FinishedHeadingLabel=文件搬运姬已安装
FinishedLabel=启动后按 Ctrl + Alt + T，试试第一次搬运。%n%n右键点击系统托盘里的角色图标，还可以看多文件搬运和斧头杂技。
FinishedLabelNoIcons=从安装目录打开 File Princess.exe，按 Ctrl + Alt + T 体验模拟搬运。

[Tasks]
Name: "desktopicon"; Description: "创建桌面角色快捷方式"; GroupDescription: "安装选项"
Name: "launch"; Description: "安装完成后立即运行"; GroupDescription: "安装选项"
Name: "autostart"; Description: "开机自动启动（登录 Windows 后）"; GroupDescription: "安装选项"; Flags: unchecked

[Files]
Source: "{#Payload}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\ASSETS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "farewell.bmp"; DestDir: "{app}"; DestName: "uninstall-art.bmp"; Flags: ignoreversion
Source: "{#Payload}\{#BuildDir}\x86_64-pc-windows-msvc\release\file-princess.exe"; DestDir: "{app}"; DestName: "File Princess.exe"; Flags: ignoreversion
#include "Assets.iss"


[Icons]
Name: "{app}\卸载 File Princess"; Filename: "{uninstallexe}"; WorkingDir: "{app}"
#ifdef VerifyOnly
Name: "{app}\TestDesktop\{code:DesktopName}"; Filename: "{app}\File Princess.exe"; WorkingDir: "{app}"; IconFilename: "{app}\assets\pet-clear-v2.ico"; Tasks: desktopicon
#else
Name: "{userprograms}\卸载 File Princess"; Filename: "{uninstallexe}"; WorkingDir: "{app}"
Name: "{userprograms}\{#Title}"; Filename: "{app}\File Princess.exe"; WorkingDir: "{app}"; IconFilename: "{app}\assets\pet-clear-v2.ico"
Name: "{userdesktop}\{code:DesktopName}"; Filename: "{app}\File Princess.exe"; WorkingDir: "{app}"; IconFilename: "{app}\assets\pet-clear-v2.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "GlassPet_97A7C6A5"; ValueData: """{app}\File Princess.exe"""; Tasks: autostart; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "GlassPet_97A7C6A5"; Tasks: not autostart; Flags: deletevalue

[Run]
Filename: "{app}\File Princess.exe"; WorkingDir: "{app}"; Tasks: launch; Flags: nowait skipifsilent; Check: CanLaunch
#endif

[UninstallDelete]
Type: files; Name: "{app}\diagnostic.log"
Type: dirifempty; Name: "{app}\assets\sprites"
Type: dirifempty; Name: "{app}\assets"
Type: dirifempty; Name: "{app}"

[Code]
var
  AlreadyRunning, Updating: Boolean;
  OldDir, OldVersion: String;

const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#ProductId}}_is1';

function InitializeSetup: Boolean;
var
  OldNumber, NewNumber: Int64;
begin
  Result := True;
  if CheckForMutexes('Local\FilePrincessRemove_{#ProductId}') then begin
    SuppressibleMsgBox('请先关闭卸载向导，再继续安装。', mbError, MB_OK, IDOK);
    Result := False;
    Exit;
  end;
  if not RegQueryStringValue(HKCU, UninstallKey, 'InstallLocation', OldDir) then Exit;
  OldDir := RemoveBackslashUnlessRoot(OldDir);
  Updating := FileExists(AddBackslash(OldDir) + 'File Princess.exe');
  if not Updating then Exit;
  RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', OldVersion);
  Log('Detected ' + OldVersion + ' in ' + OldDir);
  if StrToVersion(OldVersion, OldNumber) and StrToVersion('{#Version}', NewNumber) then
    if ComparePackedVersion(OldNumber, NewNumber) > 0 then begin
      SuppressibleMsgBox('已安装更高版本 ' + OldVersion + '，本次安装已取消。', mbInformation, MB_OK, IDOK);
      Result := False;
    end;
end;

procedure InitializeWizard;
begin
  if Updating then begin
    WizardForm.WelcomeLabel1.Caption := '更新 File Princess';
    WizardForm.WelcomeLabel2.Caption := '已安装版本 ' + OldVersion + '，本次将安装 {#Version}。' + #13#10#13#10 +
      '安装程序会在原目录更新桌宠，保留自定义素材和上次的安装选项。' + #13#10#13#10 +
      '点击“安装”后，正在运行的已安装版本会自动退出。勾选“安装完成后立即运行”即可启动新版。';
  end;
end;

function RefreshAsset(RelativeName, KnownHashes: String): Boolean;
var
  Path: String;
begin
  Path := ExpandConstant('{app}\assets\') + RelativeName;
  Result := not FileExists(Path);
  if Result then Exit;
  try
    Result := Pos('|' + Lowercase(GetSHA256OfFile(Path)) + '|', KnownHashes) > 0;
  except
    Result := False;
  end;
  if not Result then Log('Preserving custom asset: ' + RelativeName);
end;

function WindowPid(W: HWND; var PID: LongWord): LongWord;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenPet(Access: LongWord; Inherit: Boolean; PID: LongWord): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function ImagePath(H: THandle; Flags: LongWord; Buffer: String; var Count: LongWord): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitPet(H: THandle; Timeout: LongWord): LongWord;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function ClosePetHandle(H: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

function StopInstalledPet(Target: String): Boolean;
var
  W: HWND;
  H: THandle;
  PID, Count: LongWord;
  Name: String;
begin
  Result := True;
  W := FindWindowByWindowName('{#Owner}');
  if W = 0 then Exit;
  if WindowPid(W, PID) = 0 then Exit;
  H := OpenPet($101000, False, PID);
  if H = 0 then Exit;
  try
    Count := 32768;
    SetLength(Name, Count);
    if not ImagePath(H, 0, Name, Count) then Exit;
    SetLength(Name, Count);
    if CompareText(Name, Target) <> 0 then Exit;
    Log('Requesting tray exit: ' + Target);
    PostMessage(W, $0111, 7, 0);
    Result := WaitPet(H, 8000) = 0;
  finally
    ClosePetHandle(H);
  end;
end;

function CanLaunch: Boolean;
begin
  AlreadyRunning := CheckForMutexes('Local\GlassPet.8659C117');
  Result := not AlreadyRunning;
end;

function DesktopName(Param: String): String;
var
  Path: String;
  Shell, Link: Variant;
  N: Integer;
begin
  N := 1;
  Result := '{#Title}';
  while True do begin
#ifdef VerifyOnly
    Path := ExpandConstant('{app}\TestDesktop\') + Result + '.lnk';
#else
    Path := ExpandConstant('{userdesktop}\') + Result + '.lnk';
#endif
    if not FileExists(Path) and not DirExists(Path) then Exit;
    try
      Shell := CreateOleObject('WScript.Shell');
      Link := Shell.CreateShortcut(Path);
      if CompareText(Link.TargetPath, ExpandConstant('{app}\File Princess.exe')) = 0 then Exit;
    except
    end;
    N := N + 1;
    Result := Format('{#Title} (%d)', [N]);
  end;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and AlreadyRunning then
    WizardForm.FinishedLabel.Caption := '桌宠已在运行。请从系统托盘退出原来的桌宠，再从开始菜单打开 File Princess。';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Path: String;
begin
  Result := '';
#ifdef VerifyOnly
  Log('Defaults: ' + WizardSelectedTasks(False));
#endif
  Path := AddBackslash(WizardDirValue);
  if FileExists(Path + 'File Princess.exe') or FileExists(Path + 'assets\sprites.json') or FileExists(Path + 'glass_pet.exe') or FileExists(Path + 'file-princess.exe') then
  begin
    if not Updating or (CompareText(AddBackslash(OldDir), Path) <> 0) then
      Result := '该目录已有程序或角色素材，请返回并选择一个空目录。'
    else if not StopInstalledPet(Path + 'File Princess.exe') then
      Result := '未能正常关闭旧版，请从系统托盘退出文件搬运姬后重试。';
  end;
end;

#include "Uninstall.iss"
