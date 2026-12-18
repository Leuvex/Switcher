[Setup]
AppId={{70E20395-F2F0-4F39-B305-21CE521825CD}
AppName=Switcher
AppVersion={#Version}
AppVerName=Switcher {#Version} ({#Arch})
VersionInfoVersion={#Version}.0
VersionInfoDescription=Установка Switcher ({#Arch})
DefaultDirName={localappdata}\Programs\Switcher
PrivilegesRequired=lowest
DisableDirPage=no
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=no
UsePreviousTasks=yes
UsePreviousAppDir=yes
WizardStyle=modern
SetupIconFile={#InputDir}\active.ico
UninstallDisplayIcon={app}\Switcher.exe
OutputDir={#ReleaseDir}
OutputBaseFilename=Switcher-{#Version}-Setup-{#Arch}
Compression=lzma2/normal
SolidCompression=yes
MinVersion=10.0
#if Arch == "x64"
ArchitecturesAllowed=x64compatible
#else
ArchitecturesAllowed=x86compatible
#endif
AppMutex=Local\SwitcherRust.Desktop,Local\Switcher_SingleInstance
SetupMutex=Local\Switcher.Install
CloseApplications=no
RestartApplications=no
UninstallDisplayName=Switcher ({#Arch})


[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
WelcomeLabel1=Установка Switcher
WelcomeLabel2=Switcher исправляет опечатки и раскладку при наборе текста на русском и английском языках.%n%nПрограмма установится для вашей учётной записи. Настройки и личные правила сохраняются при обновлении.
FinishedHeadingLabel=Switcher установлен
FinishedLabel=Чтобы открыть настройки, щёлкните по значку Switcher в области уведомлений.

[Tasks]
Name: "desktopicon"; Description: "Создать &ярлык на рабочем столе"; GroupDescription: "Ярлыки:"; Flags: unchecked
Name: "startup"; Description: "Запускать Switcher при &входе в Windows"; GroupDescription: "Автозапуск:"; Flags: unchecked

[Files]
Source: "{#InputDir}\Switcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#InputDir}\Licenses\*"; DestDir: "{app}\Licenses"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"; Tasks: startup

[Run]
Filename: "{app}\Switcher.exe"; Description: "Запустить &Switcher"; Flags: nowait postinstall skipifsilent unchecked

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Existing: String;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\Switcher.exe')) and
    (not RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{70E20395-F2F0-4F39-B305-21CE521825CD}_is1', 'InstallLocation', Existing)
     or (CompareText(RemoveBackslashUnlessRoot(Existing), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) <> 0)) then
    Result := 'В этой папке уже есть другая копия Switcher. Выберите другую папку.';
  if WizardIsTaskSelected('startup') and
    (RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Switcher') or
     RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Switcher-Rust')) then
    Result := 'В Windows уже настроен автозапуск другой версии Switcher. Вернитесь назад и снимите флажок автозапуска.';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Dir: String;
begin
  if (CurUninstallStep <> usPostUninstall) or UninstallSilent then Exit;
  Dir := ExpandConstant('{userappdata}\Switcher-Rust\');
  if not (FileExists(Dir + 'preferences.json') or FileExists(Dir + 'preview.json')) then Exit;
  if MsgBox('Удалить настройки и личные правила Switcher для этой учётной записи?' + #13#10 +
    'Это повлияет и на другие установленные версии. Резервные копии и словари останутся на диске.',
    mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then begin
    if FileExists(Dir + 'preferences.json') then DeleteFile(Dir + 'preferences.json');
    if FileExists(Dir + 'preview.json') then DeleteFile(Dir + 'preview.json');
    if FileExists(Dir + 'preferences.json') or FileExists(Dir + 'preview.json') then
      MsgBox('Не все настройки удалось удалить. Проверьте права доступа.', mbError, MB_OK);
  end;
end;
