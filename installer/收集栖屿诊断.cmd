@echo off
rem Portable package: the diagnostics script is embedded in qiyu.exe.
start "" "%~dp0qiyu.exe" --collect-diagnostics
