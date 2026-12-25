; Inno Setup 6 用のインストーラー定義。
; 通常は installer\build.ps1 から呼び出す（配布用 exe のビルドもまとめて行う）。
; 出力先は target\installer。/DSourceExe=<パス> で別の exe を指定できる。

#ifndef SourceExe
  #define SourceExe "..\target\dist\x86_64-pc-windows-gnu\release\switchbot_doorphone_viewer.exe"
#endif

#define AppName "SwitchBot ドアホン カメラビューア"
#define AppExe "switchbot_doorphone_viewer.exe"
#define AppUrl "https://github.com/LainZero/SwitchBotDoorPhoneCameraViewer"
; バージョンは exe（元は Cargo.toml）から取り込む
#define AppVersion GetStringFileInfo(SourceExe, "ProductVersion")
#if AppVersion == ""
  #error exe からバージョンを取得できません
#endif

[Setup]
; AppId は更新時に同じアプリと判定するための ID。変更しないこと
AppId={{A89E50B3-09F9-4CA6-A37A-2552744F9C28}
AppName={#AppName}
; 起動中なら終了を促す。名前は src\main.rs の mark_running と合わせること
AppMutex=SwitchBotDoorPhoneCameraViewer_Running
CloseApplications=no
AppVersion={#AppVersion}
AppPublisher=LainZero
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\SwitchBotDoorPhoneCameraViewer
DisableProgramGroupPage=yes
; アプリは exe と同じフォルダの config.json に設定を書き込む。
; 書き込めるよう、ユーザーごとのフォルダに管理者権限なしで入れる
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir=..\target\installer
OutputBaseFilename=SwitchBotDoorPhoneCameraViewer-v{#AppVersion}-setup
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; config.json は含めない。初回起動時にアプリが作り、更新時は既存のものがそのまま残る
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Dir: String;
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  Dir := ExpandConstant('{app}');
  if FileExists(Dir + '\config.json') then
    if SuppressibleMsgBox('接続設定（カメラのパスワードや API トークンを含む）も削除しますか？' + #13#10 +
      '再インストールして使う場合は「いいえ」を選んでください。',
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    begin
      DeleteFile(Dir + '\config.json');
      RemoveDir(Dir);
    end;
end;
