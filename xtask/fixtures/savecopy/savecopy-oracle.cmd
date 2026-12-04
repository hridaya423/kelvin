@echo off
rem Kelvin: the KiCad oracle of the API command SaveCopyOfDocument (row 120 of docs/parity/12-programs.md).
rem Run this file by double click in the desktop session of the user. It opens the pcbnew window of KiCad
rem for up to 4 minutes per case, three times, and ends each pcbnew process by its process id.
rem The files that it needs are beside it: savecopy_oracle.py, savecopy_compare.py, pic_programmer.kicad_prl.
rem For each case it saves a copy of one board twice: through KiCad's pcbnew (the API server of pcbnew, the
rem call SaveCopyOfDocument of kipy) and through "kelvin api serve". Then savecopy_compare.py compares
rem the two copies (.kicad_pcb, .kicad_pro, .kicad_prl, .kicad_dru) and writes savecopy-result.txt beside this file.
rem Settings: a copy of C:\kelvin-build\kicad-config (the private settings folder of Kelvin) is made in the run
rem folder and holds "api.enable_server": true. The user's own settings (%APPDATA%\kicad) are not read or written.
rem Environment: KELVIN_EXE names a kelvin.exe built from the branch (default: C:\kelvin-build\target-shell\debug\kelvin.exe).
setlocal
set "here=%~dp0"
set "run=%here%savecopy-run"
set "py=C:\kelvin-build\kipy-venv\Scripts\python.exe"
set "pcbnew=D:\KiCad\bin\pcbnew.exe"
set "demos=D:\kelvin\ref\kicad\demos"
if not defined KELVIN_EXE set "KELVIN_EXE=C:\kelvin-build\target-shell\debug\kelvin.exe"
if not exist "%KELVIN_EXE%" echo FAULT. %KELVIN_EXE% does not exist.
if not exist "%KELVIN_EXE%" exit /b 1
if not exist "%pcbnew%" echo FAULT. %pcbnew% does not exist.
if not exist "%pcbnew%" exit /b 1
if exist "%run%" rmdir /s /q "%run%"
mkdir "%run%\tmp"
robocopy "C:\kelvin-build\kicad-config" "%run%\config" /E /NFL /NDL /NJH /NJS /NP > nul
"%py%" -I "%here%savecopy_oracle.py" config "%run%\config" "D:\KiCad\share\kicad\template"
set "KICAD_CONFIG_HOME=%run%\config"
set "KICAD_CACHE_HOME=C:\kelvin-build\kicad-cache"
set "TMP=%run%\tmp"
set "TEMP=%run%\tmp"
set "KICAD_STOCK_DATA_HOME=D:\KiCad\share\kicad"

call :one pic_noprl "%demos%\pic_programmer" pic_programmer ""
call :one pic_prl "%demos%\pic_programmer" pic_programmer "%here%pic_programmer.kicad_prl"
call :one microwave "%demos%\microwave" microwave ""

"%py%" -I "%here%savecopy_compare.py" "%run%" > "%here%savecopy-result.txt" 2>&1
type "%here%savecopy-result.txt"
echo.
echo The result is in %here%savecopy-result.txt. Ask the orchestrator to run user-files-check.
pause
exit /b 0

:one
set "case=%run%\%~1"
for %%s in (kicad kelvin) do (
  mkdir "%case%\%%s"
  robocopy "%~2" "%case%\%%s\proj" /E /XF *.lck /NFL /NDL /NJH /NJS /NP > nul
  if not "%~4"=="" copy /y "%~4" "%case%\%%s\proj\%~3.kicad_prl" > nul
)
echo case %~1: KiCad
"%py%" -I "%here%savecopy_oracle.py" kicad "%pcbnew%" "%case%\kicad\proj\%~3.kicad_pcb" "%case%\kicad\copy.kicad_pcb" "%case%\kicad"
echo case %~1: Kelvin
"%py%" -I "%here%savecopy_oracle.py" kelvin "%KELVIN_EXE%" "%case%\kelvin\proj\%~3.kicad_pcb" "%case%\kelvin\copy.kicad_pcb" "%case%\kelvin"
goto :eof
