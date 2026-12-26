; Test borderless NSIS window
Unicode true
OutFile "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\bundle\nsis\test-borderless.exe"

!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"

Page custom MyPage MyLeave

Function MyPage
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    MessageBox MB_OK "nsDialogs::Create failed"
    Abort
  ${EndIf}

  System::Call 'user32::SetWindowLong(i $HWNDPARENT, i ${GWL_STYLE}, i ${WS_POPUP}|${WS_CLIPSIBLINGS})'
  System::Call 'user32::SetWindowLong(i $HWNDPARENT, i -20, i 0)'
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i 0, i 0, i 600, i 400, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW})'

  ${NSD_CreateLabel} 50 50 500 100 "Borderless test OK"
  Pop $0
  SetCtlColors $0 0xffffff 0x000000

  nsDialogs::Show
FunctionEnd

Function MyLeave
FunctionEnd

Section
SectionEnd
