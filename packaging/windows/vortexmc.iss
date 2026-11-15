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
SetupIconFile={#Root}\vortexmc\ui\assets\vortexmc.ico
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

[Files]
Source: "{#Root}\dist\VortexMC\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; Microsoft's WebView2 Evergreen Bootstrapper (about 2 MB), run only when the runtime is missing (older Windows 10, LTSC,
; fresh VMs). Download it to packaging\windows\ before building: https://go.microsoft.com/fwlink/p/?LinkId=2124703
#ifndef Native
#if FileExists(AddBackslash(Root) + "packaging\windows\MicrosoftEdgeWebview2Setup.exe")
  #define WebView2Bootstrapper
Source: "{#Root}\packaging\windows\MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView2
#endif
#endif

; The native build (`cargo xtask package --native`, ISCC /DNative) has no WebView2 and keeps its icons in assets\.
#ifdef Native
  #define IconDir "assets"
#else
  #define IconDir "ui\assets"
#endif

[Icons]
Name: "{group}\VortexMC"; Filename: "{app}\VortexMC.exe"; IconFilename: "{app}\{#IconDir}\vortexmc.ico"
Name: "{autodesktop}\VortexMC"; Filename: "{app}\VortexMC.exe"; IconFilename: "{app}\{#IconDir}\vortexmc.ico"; Tasks: desktopicon

[Run]
#ifdef WebView2Bootstrapper
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "Installing Microsoft Edge WebView2 Runtime..."; Flags: waituntilterminated; Check: NeedsWebView2
#endif
; Not skipped when silent: after a launcher self-update the new version starts by itself.
Filename: "{app}\VortexMC.exe"; Description: "Start VortexMC"; Flags: nowait postinstall

; Player data (%APPDATA%\VortexMC: instances, worlds, accounts) is never touched by install, update or uninstall.

#ifndef Native
[Code]
// WebView2 draws the launcher window; without it the window stays blank white. Microsoft's documented check: a
// non-empty "pv" (other than 0.0.0.0) under the runtime's EdgeUpdate client key, per machine or per user.
const
  WebView2Key = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasVersion(RootKey: Integer): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(RootKey, WebView2Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function NeedsWebView2: Boolean;
begin
  Result := not (HasVersion(HKLM32) or HasVersion(HKLM64) or HasVersion(HKCU));
end;
#endif
