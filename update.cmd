@echo off
rem Updates the installed Space.pdf from the installer next to this file. Library, settings and the default-app choice stay.
rem Plain ASCII on purpose: cmd.exe misreads Cyrillic in batch files.
setlocal
title Space.pdf update
set "HERE=%~dp0"
set "APP=%LOCALAPPDATA%\Programs\Space-pdf\space-pdf.exe"
set "KEY=HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFEditorApp"
set "OLD="
set "NEW="
set "NOW="
if not exist "%HERE%Space-pdf-Setup.exe" goto nofile
if not exist "%HERE%version.txt" goto nofile
set /p NEW=<"%HERE%version.txt"
for /f "tokens=2,*" %%a in ('reg query "%KEY%" /v DisplayVersion 2^>nul') do set "OLD=%%b"
if not exist "%APP%" set "OLD="
if "%OLD%"=="%NEW%" goto same
if defined OLD echo Space.pdf %OLD% -^> %NEW%
if not defined OLD echo Installing Space.pdf %NEW%

rem Ask the program to close, never kill it: it may want to save a document first.
set /a LEFT=120
if not exist "%APP%" goto install
taskkill /im space-pdf.exe >nul 2>nul
if errorlevel 128 goto install
echo Closing Space.pdf. If it asks about unsaved changes, please answer there.
:wait
ping -n 2 127.0.0.1 >nul
call :free && goto install
set /a LEFT-=1
if %LEFT% leq 0 goto open
goto wait

:install
start "" /wait "%HERE%Space-pdf-Setup.exe" /S
for /f "tokens=2,*" %%a in ('reg query "%KEY%" /v DisplayVersion 2^>nul') do set "NOW=%%b"
if not "%NOW%"=="%NEW%" goto failed
echo Done: Space.pdf %NEW%
start "" "%APP%"
ping -n 3 127.0.0.1 >nul
exit /b 0

:same
echo Space.pdf %OLD% is already the latest stable version.
pause
exit /b 0
:open
echo Space.pdf is still open. Nothing was changed. Close it and run this file again.
pause
exit /b 1
:nofile
echo Space-pdf-Setup.exe or version.txt is missing next to this file.
pause
exit /b 1
:failed
echo The update did not finish. Close Space.pdf and run this file again.
pause
exit /b 1

rem Windows refuses to open a running program for writing. Nothing is written here.
:free
2>nul (>>"%APP%" call ) && exit /b 0
exit /b 1
