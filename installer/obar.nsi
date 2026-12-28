; Builds the setup program:  makensis installer/obar.nsi
; It needs target/release/obar.exe, or -DEXE=path. No administrator rights: everything belongs to the user.
Unicode true
; Setup itself is a 32-bit program: NSIS for Windows comes without the 64-bit kind. What it installs is 64-bit, and
; nothing it writes to is kept apart for 32-bit programs.
Target x86-unicode
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "WinVer.nsh"
!ifndef VERSION
  !define VERSION "0.3.0"
!endif
!ifndef EXE
  !define EXE "..\target\release\obar.exe"
!endif
!ifndef OUT
  !define OUT "..\target\Obar-Setup-${VERSION}.exe"
!endif

Name "Obar"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Obar"
BrandingText "Obar ${VERSION}"
ManifestDPIAware true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Obar"
VIAddVersionKey "FileDescription" "Obar Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"

!define MUI_ICON "..\crates\shell\res\obar.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "Vietnamese"
!insertmacro MUI_LANGUAGE "English"

LangString T_MAIN ${LANG_VIETNAMESE} "Obar (bắt buộc)"
LangString T_MAIN ${LANG_ENGLISH} "Obar (required)"
LangString T_AUTO ${LANG_VIETNAMESE} "Khởi động cùng Windows"
LangString T_AUTO ${LANG_ENGLISH} "Start with Windows"
LangString T_DESK ${LANG_VIETNAMESE} "Biểu tượng trên màn hình nền"
LangString T_DESK ${LANG_ENGLISH} "Desktop shortcut"
LangString T_FAIL ${LANG_VIETNAMESE} "Không cài được Obar. Hãy thoát bản đang chạy rồi thử lại."
LangString T_FAIL ${LANG_ENGLISH} "Obar could not be installed. Quit the running copy and try again."
LangString T_OLD ${LANG_VIETNAMESE} "Obar cần Windows 11 (64-bit)."
LangString T_OLD ${LANG_ENGLISH} "Obar needs Windows 11 (64-bit)."

Function .onInit
  ; The program is unpacked there. Without a window nobody else would make this folder.
  InitPluginsDir
  ${IfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP "$(T_OLD)"
    Abort
  ${EndIf}
FunctionEnd

Section "$(T_MAIN)"
  SectionIn RO
  SetOutPath "$PLUGINSDIR"
  File "/oname=obar.exe" "${EXE}"
  SetOutPath "$INSTDIR"
  File "/oname=LICENSE.txt" "..\LICENSE"
  File "/oname=NOTICE.txt" "..\NOTICE.md"
SectionEnd

; Before the program starts for the first time, so that its settings show it.
Section "$(T_AUTO)"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Obar" '"$INSTDIR\obar.exe" --startup'
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Obar"
SectionEnd

Section "$(T_DESK)"
  CreateShortcut "$DESKTOP\Obar.lnk" "$INSTDIR\obar.exe"
SectionEnd

; The program installs itself: it ends a running copy, copies its file, and adds the shortcut in Start and
; the entry in Installed apps, whose Uninstall button runs `obar.exe --uninstall`.
Section "-finish"
  ExecWait '"$PLUGINSDIR\obar.exe" --install' $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONSTOP "$(T_FAIL)"
    Abort "$(T_FAIL)"
  ${EndIf}
  ; Windows keeps old icons; let it draw them anew.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
SectionEnd
