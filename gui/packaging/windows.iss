[Setup]
AppId=io.github.josephbarbierdarnal.page
AppName=page
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\page
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
SetupIconFile=page.ico
OutputBaseFilename=page-{#Version}-windows-x64
UninstallDisplayIcon={app}\page.ico

[Files]
Source: "..\target\release\page-desktop.exe"; DestDir: "{app}"
Source: "page.ico"; DestDir: "{app}"
Source: "{#Notices}"; DestDir: "{app}"

[Icons]
Name: "{userprograms}\page"; Filename: "{app}\page-desktop.exe"; IconFilename: "{app}\page.ico"

[Registry]
Root: HKCU; Subkey: "Software\Classes\.pdf\OpenWithProgids"; ValueType: string; ValueName: "page.PDF"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\page.PDF"; ValueType: string; ValueData: "page PDF checker"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\page.PDF\DefaultIcon"; ValueType: string; ValueData: "{app}\page.ico"
Root: HKCU; Subkey: "Software\Classes\page.PDF\shell\open\command"; ValueType: string; ValueData: """{app}\page-desktop.exe"" ""%1"""
