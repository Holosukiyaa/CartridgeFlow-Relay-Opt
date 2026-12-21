; CartridgeFlow Windows 商业桌面版标准安装脚本（Inno Setup 6）
; 免管理员权限安装至 %LOCALAPPDATA%\Programs\CartridgeFlow（天然 Medium 完整性），
; 自动创建双端快捷方式、注册 .cfcard 双击文件关联、提供开机托盘自启与标准“应用与功能”卸载。

#define MyAppName "CartridgeFlow"
#define MyAppVersion "1.0.0-beta.1"
#define MyAppPublisher "CartridgeFlow Studio"
#define MyRuntimeExe "cf-runtime-native.exe"
#define MyAuthorExe "cf-author-native.exe"

[Setup]
AppId={{8E2C1B90-6F4A-4B28-9E12-7D3A4F109C55}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\..\native-desktop\dist\installer
OutputBaseFilename=CartridgeFlow-Setup-{#MyAppVersion}-x64
SetupIconFile=..\..\..\native-desktop\assets\icons\cf-runtime.ico
UninstallDisplayIcon={app}\{#MyRuntimeExe}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式（客户运行台 & 作者设计台）"; GroupDescription: "快捷方式"
Name: "autostart"; Description: "开机自动启动客户运行台（后台托盘值班）"; GroupDescription: "后台守护"; Flags: unchecked

[Files]
Source: "..\..\..\native-desktop\dist\windows-release\{#MyRuntimeExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\native-desktop\dist\windows-release\{#MyAuthorExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\native-desktop\assets\icons\cf-runtime.ico"; DestDir: "{app}\icons"; Flags: ignoreversion
Source: "..\..\..\native-desktop\assets\icons\cf-author.ico"; DestDir: "{app}\icons"; Flags: ignoreversion
Source: "..\..\..\native-desktop\dist\windows-release\starter-cards\*"; DestDir: "{app}\starter-cards"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist

[Icons]
Name: "{group}\CartridgeFlow 客户运行台"; Filename: "{app}\{#MyRuntimeExe}"; IconFilename: "{app}\icons\cf-runtime.ico"
Name: "{group}\CartridgeFlow 作者设计台"; Filename: "{app}\{#MyAuthorExe}"; IconFilename: "{app}\icons\cf-author.ico"
Name: "{group}\卸载 CartridgeFlow"; Filename: "{uninstallexe}"
Name: "{autodesktop}\CartridgeFlow 客户运行台"; Filename: "{app}\{#MyRuntimeExe}"; IconFilename: "{app}\icons\cf-runtime.ico"; Tasks: desktopicon
Name: "{autodesktop}\CartridgeFlow 作者设计台"; Filename: "{app}\{#MyAuthorExe}"; IconFilename: "{app}\icons\cf-author.ico"; Tasks: desktopicon

[Registry]
; 注册 .cfcard 卡带交付包文件关联：买家双击 .cfcard 自动拉起客户运行台导入弹窗
Root: HKCU; Subkey: "Software\Classes\.cfcard"; ValueType: string; ValueName: ""; ValueData: "CartridgeFlow.CardPackage"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\CartridgeFlow.CardPackage"; ValueType: string; ValueName: ""; ValueData: "CartridgeFlow 卡带交付包"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CartridgeFlow.CardPackage\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\icons\cf-author.ico,0"
Root: HKCU; Subkey: "Software\Classes\CartridgeFlow.CardPackage\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyRuntimeExe}"" --import ""%1"""
; 可选开机自启
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "CartridgeFlowRuntime"; ValueData: """{app}\{#MyRuntimeExe}"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#MyRuntimeExe}"; Description: "安装完成后立即启动 CartridgeFlow 客户运行台"; Flags: nowait postinstall skipifsilent
