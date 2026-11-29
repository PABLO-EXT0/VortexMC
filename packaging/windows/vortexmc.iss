; Inno Setup 6 script. Built by `cargo xtask package`: ISCC /DAppVersion=x.y.z /DRoot=<repo> vortexmc.iss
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
SetupIconFile={#Root}\packaging\icons\vortexmc.ico
UninstallDisplayIcon={app}\VortexMC.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
; Code signing: xtask passes /DSign and /Ssigntool=... when VORTEX_SIGN_COMMAND is set (packaging/README.md, Signing).
#ifdef Sign
SignTool=signtool
SignedUninstaller=yes
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[InstallDelete]
; Upgrading from the Python-era (PyInstaller) releases, which share this AppId and folder: remove only what that layout left in
; {app}. PyInstaller 6 put the interpreter, libraries and the old webview UI in _internal\; older ones put them beside the exe.
; Player data lives in %APPDATA%\VortexMC, never in {app}, and is not touched.
Type: filesandordirs; Name: "{app}\_internal"
Type: filesandordirs; Name: "{app}\ui"
Type: files; Name: "{app}\base_library.zip"
Type: files; Name: "{app}\python*.dll"
Type: files; Name: "{app}\*.pyd"

[Files]
Source: "{#Root}\dist\VortexMC\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
[Icons]
Name: "{group}\VortexMC"; Filename: "{app}\VortexMC.exe"; IconFilename: "{app}\assets\vortexmc.ico"
Name: "{autodesktop}\VortexMC"; Filename: "{app}\VortexMC.exe"; IconFilename: "{app}\assets\vortexmc.ico"; Tasks: desktopicon

[Run]
; Not skipped when silent: after a launcher self-update the new version starts by itself.
Filename: "{app}\VortexMC.exe"; Description: "Start VortexMC"; Flags: nowait postinstall

; Player data (%APPDATA%\VortexMC: instances, worlds, accounts) is never touched by install, update or uninstall.
