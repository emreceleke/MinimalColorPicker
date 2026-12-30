[Setup]
AppId=emreceleke.MinimalColorPicker
AppName=Minimal Color Picker
AppVersion=2.1.1
AppPublisher=emreceleke
AppPublisherURL=https://github.com/emreceleke/MinimalColorPicker
DefaultDirName={localappdata}\Programs\MinimalColorPicker
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.16299
DisableProgramGroupPage=yes
WizardStyle=modern
SetupIconFile=logo.ico
UninstallDisplayIcon={app}\MinimalColorPicker.exe
OutputDir=target
OutputBaseFilename=MinimalColorPicker-Setup-x64
Compression=lzma2
SolidCompression=yes
AppMutex=Local\MinimalColorPickerRust
[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
[Tasks]
Name: startup; Description: "Windows ile başlat"; Flags: unchecked; Languages: turkish
Name: startup; Description: "Start with Windows"; Flags: unchecked; Languages: english
[Files]
Source: "target\release\MinimalColorPicker.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE.txt"; DestDir: "{app}"
[Icons]
Name: "{autoprograms}\Minimal Color Picker"; Filename: "{app}\MinimalColorPicker.exe"
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MinimalColorPicker"; ValueData: """{app}\MinimalColorPicker.exe"" --startup"; Tasks: startup
[Run]
Filename: "{app}\MinimalColorPicker.exe"; Description: "{cm:LaunchProgram,Minimal Color Picker}"; Flags: nowait postinstall skipifsilent
[Code]
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Cmd: String;
  RunKey: String;
begin
  if Step = usUninstall then begin
    RunKey := 'Software\Microsoft\Windows\CurrentVersion\Run';
    if RegQueryStringValue(HKCU, RunKey, 'MinimalColorPicker', Cmd) then
      if CompareText(Cmd, ExpandConstant('"{app}\MinimalColorPicker.exe" --startup')) = 0 then
        RegDeleteValue(HKCU, RunKey, 'MinimalColorPicker');
  end;
end;
