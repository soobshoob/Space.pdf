Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFEditorApp"
Name "Space.pdf"
OutFile "dist\Space-pdf-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Space-pdf"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "icons\icon.ico"
!define MUI_UNICON "icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\space-pdf.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Ukrainian"
!insertmacro MUI_LANGUAGE "English"
LangString NOWV ${LANG_UKRAINIAN} "Для роботи потрібен Microsoft Edge WebView2 Runtime. У Windows 11 він уже є. Відкрити сторінку завантаження Microsoft?"
LangString NOWV ${LANG_ENGLISH} "The app needs Microsoft Edge WebView2 Runtime. Windows 11 already has it. Open the Microsoft download page?"
Var UPD
; Обновление из самой программы (/S /UPDATE): подождать, пока закроются все окна, поставить версию и открыть программу снова.
; Окна просим закрыться, а не обрываем: в них могут быть несохранённые документы.
Function .onInit
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${If} ${Errors}
    Return
  ${EndIf}
  StrCpy $UPD 1
  ${IfNot} ${FileExists} "$INSTDIR\space-pdf.exe"
    Return
  ${EndIf}
  StrCpy $R2 0
  ${Do}
    Sleep 500
    ClearErrors
    FileOpen $R3 "$INSTDIR\space-pdf.exe" a
    ${IfNot} ${Errors}
      FileClose $R3
      Return
    ${EndIf}
    IntOp $R2 $R2 + 1
    ${If} $R2 == 6
      nsExec::Exec 'taskkill /im space-pdf.exe'
      Pop $R4
    ${EndIf}
  ${LoopUntil} $R2 >= 240
  ; Человек оставил окно открытым: ничего не меняем.
  Exec '"$INSTDIR\space-pdf.exe"'
  Quit
FunctionEnd
Section
  SetOutPath "$INSTDIR"
  File "dist\Space-pdf\space-pdf.exe"
  File "dist\Space-pdf\pdfium.dll"
  File "dist\Space-pdf\WebView2Loader.dll"
  File /r "dist\Space-pdf\licenses"
  CreateShortcut "$SMPROGRAMS\Space.pdf.lnk" "$INSTDIR\space-pdf.exe"
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.pdf" "" "PDF"
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.pdf\shell\open\command" "" '"$INSTDIR\space-pdf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.pdf\OpenWithProgids" "PDFEditorApp.pdf" ""
  ; Имя и значок в списке «чем открыть».
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.pdf\DefaultIcon" "" "$INSTDIR\space-pdf.exe,-32513"
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.pdf\Application" "ApplicationName" "Space.pdf"
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.pdf\Application" "ApplicationIcon" "$INSTDIR\space-pdf.exe,0"
  WriteRegStr HKCU "Software\PDFEditorApp\Capabilities" "ApplicationIcon" "$INSTDIR\space-pdf.exe,0"
  WriteRegStr HKCU "Software\Classes\Applications\space-pdf.exe" "FriendlyAppName" "Space.pdf"
  WriteRegStr HKCU "Software\Classes\Applications\space-pdf.exe\shell\open\command" "" '"$INSTDIR\space-pdf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\space-pdf.exe\SupportedTypes" ".pdf" ""
  ; Office: только пункт в «Открыть с помощью», программа по умолчанию не меняется.
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.view" "" "Space.pdf"
  WriteRegStr HKCU "Software\Classes\PDFEditorApp.view\shell\open\command" "" '"$INSTDIR\space-pdf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.docx\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.doc\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.rtf\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.xlsx\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.xls\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.xlsm\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.csv\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.pptx\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\Classes\.ppt\OpenWithProgids" "PDFEditorApp.view" ""
  WriteRegStr HKCU "Software\PDFEditorApp\Capabilities" "ApplicationName" "Space.pdf"
  WriteRegStr HKCU "Software\PDFEditorApp\Capabilities" "ApplicationDescription" "Space.pdf"
  WriteRegStr HKCU "Software\PDFEditorApp\Capabilities\FileAssociations" ".pdf" "PDFEditorApp.pdf"
  WriteRegStr HKCU "Software\RegisteredApplications" "PDFEditorApp" "Software\PDFEditorApp\Capabilities"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Прежнее имя программы: убрать её файлы и ярлык. Ключи реестра те же, поэтому выбор «открывать PDF этой программой» остаётся.
  StrCpy $1 "$LOCALAPPDATA\Programs\PDF Editor"
  Delete "$1\pdf-editor.exe"
  Delete "$1\pdfium.dll"
  Delete "$1\WebView2Loader.dll"
  Delete "$1\uninstall.exe"
  RMDir /r "$1\licenses"
  RMDir "$1"
  Delete "$SMPROGRAMS\PDF Editor.lnk"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Space.pdf"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.23.0"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\space-pdf.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_YESNO|MB_ICONINFORMATION "$(NOWV)" IDNO +2
    ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'
  ${If} $UPD == 1
    Exec '"$INSTDIR\space-pdf.exe"'
  ${EndIf}
SectionEnd
Section "Uninstall"
  DeleteRegValue HKCU "Software\Classes\.docx\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.doc\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.rtf\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.xlsx\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.xls\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.xlsm\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.csv\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.pptx\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegValue HKCU "Software\Classes\.ppt\OpenWithProgids" "PDFEditorApp.view"
  DeleteRegKey HKCU "Software\Classes\PDFEditorApp.view"
  Delete "$SMPROGRAMS\Space.pdf.lnk"
  Delete "$INSTDIR\space-pdf.exe"
  Delete "$INSTDIR\pdfium.dll"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\licenses"
  RMDir "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\Space-pdf-update"
  DeleteRegKey HKCU "Software\Classes\PDFEditorApp.pdf"
  DeleteRegKey HKCU "Software\Classes\Applications\space-pdf.exe"
  DeleteRegValue HKCU "Software\Classes\.pdf\OpenWithProgids" "PDFEditorApp.pdf"
  DeleteRegKey HKCU "Software\PDFEditorApp"
  DeleteRegValue HKCU "Software\RegisteredApplications" "PDFEditorApp"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
