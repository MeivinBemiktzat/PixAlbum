; PixAlbum installer: one file with the program, stickers, fonts and face models.
Unicode true
SetCompressor /SOLID lzma
SetCompressorDictSize 64
ManifestDPIAware true
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh
!include WinVer.nsh

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PixAlbum"
Name "פיקסאלבום"
OutFile "..\dist\PixAlbum-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\PixAlbum"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
BrandingText "פיקסאלבום ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1037 "ProductName" "PixAlbum"
VIAddVersionKey /LANG=1037 "FileDescription" "התקנת פיקסאלבום"
VIAddVersionKey /LANG=1037 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1037 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1037 "LegalCopyright" "PixAlbum"

!define MUI_ICON "..\res\app.ico"
!define MUI_UNICON "..\res\app.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_HEADERIMAGE_BITMAP_RTL "header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP_RTL "header.bmp"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "ברוכים הבאים לפיקסאלבום"
!define MUI_WELCOMEPAGE_TEXT "סטודיו חכם למיון תמונות וליצירת אלבומים משפחתיים.$\r$\n$\r$\nההתקנה כוללת את כל מה שצריך: סגנונות, מדבקות, גופנים, זיהוי פנים ומנוע AI מקומי. היא נמשכת פחות מדקה ואינה דורשת הרשאות מנהל.$\r$\n$\r$\nלחצו על הבא כדי להמשיך."
!define MUI_FINISHPAGE_TITLE "פיקסאלבום מוכנה"
!define MUI_FINISHPAGE_TEXT "ההתקנה הסתיימה. אפשר לפתוח את התוכנה, לבחור תיקיית תמונות ולהתחיל ליצור אלבום."
!define MUI_FINISHPAGE_RUN "$INSTDIR\PixAlbum.exe"
!define MUI_FINISHPAGE_RUN_TEXT "פתיחת פיקסאלבום עכשיו"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Hebrew"

; Asks to close a running copy; a silent install closes it, which also saves the album.
!macro CloseApp un
Function ${un}CloseApp
  StrCpy $1 0
  again:
  FindWindow $0 "PixAlbumWindow"
  StrCmp $0 0 done
  IfSilent +2
  MessageBox MB_OKCANCEL|MB_ICONINFORMATION|MB_RTLREADING|MB_RIGHT "פיקסאלבום פתוחה כעת. לחצו על אישור כדי לשמור את האלבום ולסגור אותה." IDCANCEL stop
  SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=5000
  Sleep 3000
  IntOp $1 $1 + 1
  IntCmp $1 5 stop again stop
  stop:
  Abort "התוכנה עדיין פתוחה. סגרו אותה והפעילו שוב."
  done:
FunctionEnd
!macroend
!insertmacro CloseApp ""
!insertmacro CloseApp "un."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP|MB_RTLREADING|MB_RIGHT "פיקסאלבום פועלת ב-Windows 10 ומעלה, בגרסת 64 סיביות." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "פיקסאלבום" MAIN
  SectionIn RO
  Call CloseApp
  SetOutPath "$INSTDIR"
  File "..\app\PixAlbum.exe"
  ; bundled assets are replaced as a whole; the user's own stickers live in AppData
  RMDir /r "$INSTDIR\assets\stickers"
  File /r /x "*.part" "..\app\assets"
  RMDir /r "$INSTDIR\llm"
  File /r "..\app\llm"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\פיקסאלבום.lnk" "$INSTDIR\PixAlbum.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "פיקסאלבום (PixAlbum)"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "PixAlbum"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\PixAlbum.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" "$0"
SectionEnd

Section "קיצור דרך בשולחן העבודה" DESK
  CreateShortcut "$DESKTOP\פיקסאלבום.lnk" "$INSTDIR\PixAlbum.exe"
SectionEnd

LangString D1 ${LANG_HEBREW} "התוכנה, המדבקות, הגופנים, מודלי זיהוי הפנים ומנוע ה-AI המקומי."
LangString D2 ${LANG_HEBREW} "סמל לפתיחה מהירה בשולחן העבודה."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${MAIN} $(D1)
  !insertmacro MUI_DESCRIPTION_TEXT ${DESK} $(D2)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Projects and settings in AppData are kept on purpose.
Section "Uninstall"
  Call un.CloseApp
  Delete "$INSTDIR\PixAlbum.exe"
  RMDir /r "$INSTDIR\assets"
  RMDir /r "$INSTDIR\llm"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\פיקסאלבום.lnk"
  Delete "$DESKTOP\פיקסאלבום.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
