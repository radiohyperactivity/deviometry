; The Windows installer, made with Inno Setup 6 (https://jrsoftware.org/isinfo.php):
;
;   iscc /DVersion=0.1.0 /DNumericVersion=0.1.0 tools\windows-installer.iss
;
; It needs the program at dist\deviometry.exe and the icon at dist\deviometry.ico, which
;   cargo run -p gui --example windows-icon -- dist\deviometry.ico
; writes. The installer is written to dist\deviometry-windows-x64-setup.exe.
;
; Copyright (C) 2026 Claude and Bård Bjerke Johannessen
; SPDX-License-Identifier: GPL-3.0-only

#ifndef Version
  #error Give the version, such as /DVersion=0.1.0-beta.1
#endif
#ifndef NumericVersion
  #error Give the plain version, such as /DNumericVersion=0.1.0
#endif

#define Url "https://github.com/radiohyperactivity/deviometry"
; How Windows recognises the app when updating or removing it. Don't change it once people
; have installed the app.
#define AppGuid "6E76C614-C6EC-485B-A988-4C57C14F2750"

[Setup]
AppId={{{#AppGuid}
AppName=Deviometry
AppVersion={#Version}
AppPublisher=Bård Bjerke Johannessen
AppCopyright=Copyright © 2026 Claude and Bård Bjerke Johannessen
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
AppUpdatesURL={#Url}/releases
VersionInfoVersion={#NumericVersion}
; Paths below are from the project folder.
SourceDir=..
OutputDir=dist
OutputBaseFilename=deviometry-windows-x64-setup
SetupIconFile=dist\deviometry.ico
UninstallDisplayIcon={app}\deviometry.exe
; For the current user, without administrator rights, unless the user chooses all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Deviometry
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "dist\deviometry.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "MEASUREMENT.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "licences\*"; DestDir: "{app}\licences"; Flags: ignoreversion recursesubdirs
; The icon and screenshots shown in the README.
Source: "docs\*"; DestDir: "{app}\docs"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Deviometry"; Filename: "{app}\deviometry.exe"
Name: "{autodesktop}\Deviometry"; Filename: "{app}\deviometry.exe"; Tasks: desktopicon

[Run]
; On a first install, offer the steps for the dongle's WinUSB driver, which is installed
; separately with Zadig, rather than starting the app before it can open the dongle.
Filename: "{#Url}#windows"; Description: "Show how to set up the dongle's driver"; Flags: shellexec postinstall skipifsilent nowait; Check: IsFirstInstall
Filename: "{app}\deviometry.exe"; Description: "{cm:LaunchProgram,Deviometry}"; Flags: nowait postinstall skipifsilent unchecked; Check: IsFirstInstall
Filename: "{app}\deviometry.exe"; Description: "{cm:LaunchProgram,Deviometry}"; Flags: nowait postinstall skipifsilent; Check: not IsFirstInstall

[Code]
var
  FirstInstall: Boolean;

function InitializeSetup: Boolean;
var
  Key: String;
begin
  // Looked up before installing, since installing adds the key.
  Key := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppGuid}}_is1';
  FirstInstall := not (RegKeyExists(HKCU, Key) or RegKeyExists(HKLM, Key));
  Result := True;
end;

function IsFirstInstall: Boolean;
begin
  Result := FirstInstall;
end;
