; Inno Setup 6 script. Built by packaging/build.py: ISCC /DAppVersion=x.y.z /DRoot=<repo> vortexmc.iss
; Per-user install (no administrator prompt). Silent updates run: VortexMC-x.y.z-setup.exe /SILENT /SUPPRESSMSGBOXES /CLOSEAPPLICATIONS /NORESTART
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Root
  #define Root "..\.."
#endif

[Setup]
; Fixed for the life of the product: it is how a newer installer finds the install it replaces.
AppId={{6B0A4C1E-3F4D-4E57-9A52-7C1D8E2B90A4}
AppName=VortexMC
AppVersion={#AppVersion}
AppVerName=VortexMC {#AppVersion}
AppPublisher=VortexMC
DefaultDirName={autopf}\VortexMC
DefaultGroupName=VortexMC
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#Root}\dist
OutputBaseFilename=VortexMC-{#AppVersion}-setup
SetupIconFile={#Root}\vortexmc\ui\assets\vortexmc.ico
UninstallDisplayIcon={app}\VortexMC.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
; Code signing: build.py passes /DSign and /Ssigntool=... when VORTEX_SIGN_COMMAND is set (packaging/README.md, Signing).
#ifdef Sign
SignTool=signtool
SignedUninstaller=yes
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#Root}\dist\VortexMC\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\VortexMC"; Filename: "{app}\VortexMC.exe"
Name: "{autodesktop}\VortexMC"; Filename: "{app}\VortexMC.exe"; Tasks: desktopicon

[Run]
; Not skipped when silent: after a launcher self-update the new version starts by itself.
Filename: "{app}\VortexMC.exe"; Description: "Start VortexMC"; Flags: nowait postinstall

; Player data (%APPDATA%\VortexMC: instances, worlds, accounts) is never touched by install, update or uninstall.
