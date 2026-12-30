@echo off
rem  Tools Support. Design and development: Bielov Solutions, https://www.bielovsolutions.com
rem
rem  Asks a few questions and gives the token of the first lead.
chcp 65001 >nul
title Tools Support
start "" /b /wait "%~dp0ToolsSupport.exe" lead
if errorlevel 2 pause
if errorlevel 1 exit /b
start "" "%~dp0ToolsSupport.exe"
