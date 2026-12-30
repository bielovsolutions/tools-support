@echo off
rem  Tools Support. Design and development: Bielov Solutions, https://www.bielovsolutions.com
rem
rem  Starts the app as on a new computer. The old data is renamed, not deleted.
chcp 65001 >nul
setlocal
set "DATA=%APPDATA%\ToolsSupport"

taskkill /im ToolsSupport.exe /f >nul 2>&1
timeout /t 1 /nobreak >nul

if not exist "%DATA%" goto start

set "NUMBER=1"
:find
set "OLD=%DATA%-old-%NUMBER%"
if exist "%OLD%" set /a NUMBER+=1 & goto find

move "%DATA%" "%OLD%" >nul
if errorlevel 1 goto failed
echo Прежние данные сохранены здесь: %OLD%

:start
start "" "%~dp0ToolsSupport.exe"
exit /b 0

:failed
echo Не получилось переименовать папку %DATA%
echo Закройте Tools Support через значок в трее и запустите этот файл ещё раз.
pause
exit /b 1
