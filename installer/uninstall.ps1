﻿$ErrorActionPreference='Stop'
$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Qiyu'
$entry=Get-ItemProperty -LiteralPath $key -ErrorAction Stop
$installDir=[IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\'); $exePath=Join-Path $installDir 'qiyu.exe'
if($entry.InstallLocation -ine $installDir -or $entry.DisplayName -cne '栖屿 Qiyu' -or [Diagnostics.FileVersionInfo]::GetVersionInfo($exePath).ProductName -cne '栖屿 Qiyu'){throw '只允许从已登记的栖屿安装目录卸载。'}
if(Get-Process qiyu -ErrorAction SilentlyContinue | Where-Object Path -eq $exePath){throw '请先从托盘退出栖屿，再卸载。'}
$shell=New-Object -ComObject WScript.Shell
$links=@((Join-Path $shell.SpecialFolders.Item('Desktop') '栖屿.lnk'),(Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\栖屿.lnk'),(Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\栖屿设置.lnk'),(Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\收集栖屿诊断.lnk'))
foreach($path in $links){if((Test-Path -LiteralPath $path) -and $shell.CreateShortcut($path).TargetPath -eq $exePath){Remove-Item -LiteralPath $path}}
$runKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$registeredRun=(Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue).Qiyu
if($registeredRun -eq ('"'+$exePath+'"') -or $registeredRun -eq $exePath){Remove-ItemProperty -LiteralPath $runKey -Name Qiyu}
Remove-Item -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Qiyu' -ErrorAction SilentlyContinue
foreach($name in @('qiyu.exe','qiyu-codex-adapter.exe','qiyu-previous.exe','qiyu-v0.2-backup.exe','THIRD_PARTY_NOTICES.txt','LICENSE','uninstall.ps1','收集栖屿诊断.cmd','scripts\collect-diagnostics.ps1')){
    $path=Join-Path $installDir $name;if(Test-Path -LiteralPath $path){Remove-Item -LiteralPath $path}
}
$tools=Join-Path $installDir 'scripts'
if((Test-Path -LiteralPath $tools) -and -not(Get-ChildItem -LiteralPath $tools -Force)){Remove-Item -LiteralPath $tools}
if(-not(Get-ChildItem -LiteralPath $installDir -Force)){Remove-Item -LiteralPath $installDir}
Write-Output '栖屿已卸载。待办、饮水记录和设置仍保存在本机用户数据目录中。'
