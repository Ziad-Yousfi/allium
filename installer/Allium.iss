; Installateur Allium — Inno Setup 6
; Compiler avec build-setup.bat (ou ISCC.exe installer\Allium.iss)

#define MyAppName "Allium"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "Allium"
#define MyAppExeName "Allium.exe"
#define MyAppId "{{7C4F2B7A-9B31-4D2E-8A55-2D1F6C5B0E11}"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
VersionInfoVersion={#MyAppVersion}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=output
OutputBaseFilename=Allium-Setup-{#MyAppVersion}
SetupIconFile=..\desktop\Assets\allium.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
DisableWelcomePage=no

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "payload\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function WebView2Installed: Boolean;
begin
  Result :=
    RegKeyExists(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key) or
    RegKeyExists(HKLM, 'SOFTWARE\' + WebView2Key) or
    RegKeyExists(HKCU, 'Software\' + WebView2Key);
end;

function InitializeSetup: Boolean;
begin
  Result := True;
  if not WebView2Installed then
    MsgBox(
      'Le composant WebView2 de Microsoft est absent.' + #13#10 +
      'Installe "Microsoft Edge WebView2 Runtime" avant de lancer Allium.' + #13#10#13#10 +
      'Windows 11 le contient déjà.' + #13#10 +
      'Téléchargement : https://developer.microsoft.com/microsoft-edge/webview2/',
      mbInformation, MB_OK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    if MsgBox(
      'Supprimer aussi les conversations et les réglages ?' + #13#10 +
      '(dossier ' + ExpandConstant('{userappdata}\Allium') + ')',
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\Allium'), True, True, True);
end;
