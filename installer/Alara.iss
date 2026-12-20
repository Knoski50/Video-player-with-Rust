#ifndef Version
#define Version "0.3.3"
#endif
[Setup]
AppId=Alara.Knoski50
AppName=Alara
AppVersion={#Version}
AppPublisher=Knoski50
AppPublisherURL=https://github.com/Knoski50/Video-player-with-Rust
DefaultDirName={localappdata}\Programs\Alara
DefaultGroupName=Alara
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
SetupIconFile=..\assets\alara.ico
UninstallDisplayIcon={app}\alara.exe
OutputDir=..\dist
OutputBaseFilename=Alara-Setup
Compression=lzma2/fast
SolidCompression=yes
ChangesAssociations=yes
DisableProgramGroupPage=yes
CloseApplications=yes
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "openwith"; Description: "Add Alara to Open with for common media files"; Flags: unchecked
Name: "captions"; Description: "Download offline AI captions and Whisper Base (about 155 MB)"; Flags: unchecked
Name: "torrent"; Description: "Download the BitTorrent extension (about 15 MB)"; Flags: unchecked
Name: "explorer"; Description: "Add Play and Queue commands to File Explorer"; Flags: unchecked
[Files]
Source: "..\payload\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{group}\Alara"; Filename: "{app}\alara.exe"
Name: "{autodesktop}\Alara"; Filename: "{app}\alara.exe"; Tasks: desktopicon
[Registry]
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Alara"; ValueData: "Software\Alara\Capabilities"; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Alara"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Play local video and audio with Alara"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp4"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mkv"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mov"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webm"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avi"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flv"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wmv"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4v"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpg"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpeg"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp3"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wav"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flac"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aac"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4a"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".opus"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ogg"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m3u"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Alara\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m3u8"; ValueData: "Alara.Media"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Alara.Media"; ValueType: string; ValueData: "Alara media"; Flags: uninsdeletekey; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Alara.Media\DefaultIcon"; ValueType: string; ValueData: """{app}\alara.exe"",0"; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\Alara.Media\shell\open\command"; ValueType: string; ValueData: """{app}\alara.exe"" ""%1"""; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mov\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.avi\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.flv\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.wmv\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.m4v\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mpg\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mpeg\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.mp3\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.wav\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.flac\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.aac\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.m4a\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.opus\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.ogg\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.m3u\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKCU; Subkey: "Software\Classes\.m3u8\OpenWithProgids"; ValueType: string; ValueName: "Alara.Media"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
[Run]
Filename: "{app}\alara.exe"; Parameters: "--explorer-enable"; Tasks: explorer; Flags: runhidden waituntilterminated
Filename: "{app}\alara.exe"; Parameters: "--install captions"; Tasks: captions; StatusMsg: "Installing offline captions..."
Filename: "{app}\alara.exe"; Parameters: "--install torrent"; Tasks: torrent; StatusMsg: "Installing torrent support..."
Filename: "{app}\alara.exe"; Description: "Launch Alara"; Flags: postinstall nowait skipifsilent
[UninstallRun]
Filename: "{app}\alara.exe"; Parameters: "--explorer-disable"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "AlaraExplorer"
[UninstallDelete]
Type: filesandordirs; Name: "{app}\components\whisper"
Type: filesandordirs; Name: "{app}\components\torrent"
Type: files; Name: "{app}\components\ggml-*.bin"
Type: dirifempty; Name: "{app}\components"
