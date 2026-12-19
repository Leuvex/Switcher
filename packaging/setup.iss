[Setup]
AppId={{70E20395-F2F0-4F39-B305-21CE521825CD}
AppName=Switcher
AppVersion={#Version}
AppVerName=Switcher {#Version} ({#Arch})
VersionInfoVersion={#Version}.0
VersionInfoDescription=Switcher Setup ({#Arch})
DefaultDirName={localappdata}\Programs\Switcher
PrivilegesRequired=lowest
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=no
UsePreviousTasks=yes
ShowLanguageDialog=yes
LanguageDetectionMethod=uilanguage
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
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
ru.WelcomeLabel1=Установка Switcher
ru.WelcomeLabel2=Switcher исправляет опечатки и раскладку при наборе текста на русском и английском языках.%n%nПрограмма установится для вашей учётной записи. Настройки и личные правила сохраняются при обновлении.
ru.FinishedHeadingLabel=Switcher установлен
ru.FinishedLabel=Чтобы открыть настройки, щёлкните по значку Switcher в области уведомлений.
en.WelcomeLabel1=Install Switcher
en.WelcomeLabel2=Switcher corrects typos and keyboard layout mistakes as you type in English and Russian.%n%nSetup installs Switcher for your account. Updates keep your settings and personal rules.
en.FinishedHeadingLabel=Switcher is installed
en.FinishedLabel=Click the Switcher icon in the notification area to open settings.

[CustomMessages]
ru.Desktop=Создать &ярлык на рабочем столе
en.Desktop=Create a &desktop shortcut
ru.Shortcuts=Ярлыки:
en.Shortcuts=Shortcuts:
ru.Startup=Запускать Switcher при &входе в Windows
en.Startup=Start Switcher when I &sign in to Windows
ru.StartupGroup=Автозапуск:
en.StartupGroup=Startup:
ru.Launch=Запустить &Switcher
en.Launch=Launch &Switcher
ru.UpgradePath=Чтобы обновить Switcher, используйте папку установленной версии:
en.UpgradePath=To update Switcher, use the existing installation folder:
ru.Existing=В этой папке уже есть другая копия Switcher. Выберите другую папку.
en.Existing=This folder already contains another copy of Switcher. Choose a different folder.
ru.Conflict=В Windows уже настроен автозапуск другой версии Switcher. Вернитесь назад и снимите флажок автозапуска.
en.Conflict=Another version of Switcher starts when you sign in. Go back and clear the startup checkbox.
ru.RemoveSettings=Удалить настройки и личные правила Switcher для этой учётной записи?%nЭто повлияет и на другие установленные версии. Резервные копии и словари останутся на диске.
en.RemoveSettings=Delete Switcher settings and personal rules for this account?%nThis affects other installed versions. Backups and dictionaries will stay on disk.
ru.RemoveError=Не все настройки удалось удалить. Проверьте права доступа.
en.RemoveError=Some settings could not be deleted. Check file permissions.
ru.LanguageError=Не удалось сохранить выбор языка. Язык можно выбрать в настройках Switcher.
en.LanguageError=Could not save the language choice. You can select a language in Switcher settings.

[Tasks]
Name: "desktopicon"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked
Name: "startup"; Description: "{cm:Startup}"; GroupDescription: "{cm:StartupGroup}"; Flags: unchecked

[Files]
Source: "{#InputDir}\Switcher.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#InputDir}\Licenses\*"; DestDir: "{app}\Licenses"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\Switcher"; Filename: "{app}\Switcher.exe"; WorkingDir: "{app}"; Tasks: startup

[Run]
Filename: "{app}\Switcher.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent unchecked

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Existing: String;
begin
  Result := '';
  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{70E20395-F2F0-4F39-B305-21CE521825CD}_is1', 'InstallLocation', Existing) and
    FileExists(AddBackslash(Existing) + 'Switcher.exe') and
    (CompareText(RemoveBackslashUnlessRoot(Existing), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) <> 0) then
  begin
    Result := CustomMessage('UpgradePath') + ' ' + Existing;
    Exit;
  end;
  if FileExists(ExpandConstant('{app}\Switcher.exe')) and
    (not RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{70E20395-F2F0-4F39-B305-21CE521825CD}_is1', 'InstallLocation', Existing)
     or (CompareText(RemoveBackslashUnlessRoot(Existing), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) <> 0)) then
    Result := CustomMessage('Existing');
  if WizardIsTaskSelected('startup') and
    (RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Switcher') or
     RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Switcher-Rust')) then
    Result := CustomMessage('Conflict');
end;

function GetUserDefaultUILanguage: Word;
  external 'GetUserDefaultUILanguage@kernel32.dll stdcall';

procedure CurStepChanged(Step: TSetupStep);
var
  Dir, Temp, Code: String;
begin
  if Step <> ssPostInstall then Exit;
  Dir := ExpandConstant('{userappdata}\Switcher-Rust\');
  if FileExists(Dir + 'preferences.json') or FileExists(Dir + 'preview.json') then Exit;
  if (ActiveLanguage = 'ru') = ((GetUserDefaultUILanguage and $3FF) = 25) then Exit;
  if ActiveLanguage = 'ru' then Code := 'ru-RU' else Code := 'en-US';
  Temp := ExpandConstant('{tmp}\switcher-language.json');
  if not ForceDirectories(Dir) or
    not SaveStringToFile(Temp, '{"ui_language":"' + Code + '","disabled":false,"apps":[],"rules":[[],[],[]]}', False) or
    not CopyFile(Temp, Dir + 'preferences.json', True) then
    SuppressibleMsgBox(CustomMessage('LanguageError'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Dir: String;
begin
  if (CurUninstallStep <> usPostUninstall) or UninstallSilent then Exit;
  Dir := ExpandConstant('{userappdata}\Switcher-Rust\');
  if not (FileExists(Dir + 'preferences.json') or FileExists(Dir + 'preview.json')) then Exit;
  if MsgBox(CustomMessage('RemoveSettings'),
    mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then begin
    if FileExists(Dir + 'preferences.json') then DeleteFile(Dir + 'preferences.json');
    if FileExists(Dir + 'preview.json') then DeleteFile(Dir + 'preview.json');
    if FileExists(Dir + 'preferences.json') or FileExists(Dir + 'preview.json') then
      MsgBox(CustomMessage('RemoveError'), mbError, MB_OK);
  end;
end;
