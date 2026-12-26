; Test simple NSIS custom page
Unicode true
OutFile "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\bundle\nsis\test-simple.exe"

!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"

Page custom MyPage MyLeave

Function MyPage
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    MessageBox MB_OK "Create failed"
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 50 50 200 50 "Hello NSIS Custom Page"
  Pop $0
  SetCtlColors $0 0x000000 0xffffff

  nsDialogs::Show
FunctionEnd

Function MyLeave
FunctionEnd

Section
SectionEnd
