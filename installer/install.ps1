param([string]$SourceExecutable, [string]$InstallDirectory, [switch]$NoLaunch)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'brand-upgrade.ps1')
if(!$SourceExecutable){
    $packaged=Join-Path $PSScriptRoot '..\qiyu.exe'
    $SourceExecutable=if(Test-Path -LiteralPath $packaged){$packaged}else{Join-Path $PSScriptRoot '..\target\release\qiyu.exe'}
}
$source=(Get-Item -LiteralPath $SourceExecutable).FullName
$pe=[Diagnostics.FileVersionInfo]::GetVersionInfo($source)
if($pe.ProductName -cne '栖屿 Qiyu' -or $pe.OriginalFilename -ine 'qiyu.exe'){throw '找不到带有栖屿产品信息的主程序，请重新构建。'}
$previous=Get-OwnedInstall $true; $current=Get-OwnedInstall $false
if(!$InstallDirectory){$InstallDirectory=if($current){$current}elseif($previous){$previous}else{Join-Path $env:LOCALAPPDATA 'Programs\Qiyu'}}
$installDir=[IO.Path]::GetFullPath($InstallDirectory).TrimEnd('\'); Assert-BrandTarget $installDir
$exe=Join-Path $installDir 'qiyu.exe'; $links=Get-BrandLinks '栖屿'; $desktop=$true; $start=$false
if($current){$desktop=Test-LinkTarget $links[0] (Join-Path $current 'qiyu.exe');$start=(Test-OwnedRun Qiyu (Join-Path $current 'qiyu.exe')) -and (Test-AutostartAllowed Qiyu)}
elseif($previous){$oldExe=Join-Path $previous 'jarvis.exe';$desktop=Test-LinkTarget (Get-BrandLinks '贾维斯')[0] $oldExe;$start=(Test-OwnedRun Jarvis $oldExe) -and (Test-AutostartAllowed Jarvis)}
if(Get-Process qiyu -ErrorAction SilentlyContinue | Where-Object Path -eq $exe){throw '请先从托盘退出栖屿，再运行安装程序。'}
New-Item -ItemType Directory -Path $installDir -Force | Out-Null
if($source -ine $exe){
    if(Test-Path -LiteralPath $exe){Copy-Item -LiteralPath $exe -Destination (Join-Path $installDir 'qiyu-previous.exe') -Force}
    Copy-Item -LiteralPath $source -Destination $exe -Force
}
$adapter=Join-Path (Split-Path $source) 'qiyu-codex-adapter.exe'
if((Test-Path -LiteralPath $adapter) -and $adapter -ine (Join-Path $installDir 'qiyu-codex-adapter.exe')){Copy-Item -LiteralPath $adapter -Destination $installDir -Force}
foreach($f in @('LICENSE','THIRD_PARTY_NOTICES.txt')){$src=(Get-Item -LiteralPath (Join-Path $PSScriptRoot "..\$f")).FullName;if($src -ine (Join-Path $installDir $f)){Copy-Item -LiteralPath $src -Destination $installDir -Force}}
$uninstaller=Join-Path $installDir 'uninstall.ps1';Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'uninstall.ps1') -Destination $uninstaller -Force
$shell=New-Object -ComObject WScript.Shell; $arguments=@('','','--settings','--collect-diagnostics')
for($i=0;$i -lt $links.Length;$i++){
    if($i -eq 0 -and !$desktop){continue}
    $link=$shell.CreateShortcut($links[$i]);$link.TargetPath=$exe;$link.Arguments=$arguments[$i];$link.WorkingDirectory=$installDir;$link.IconLocation="$exe,0";$link.Description='栖屿 Qiyu';$link.Save()
}
if($start){New-Item -Path $runKey -Force|Out-Null;New-ItemProperty -LiteralPath $runKey -Name Qiyu -Value ('"'+$exe+'"') -PropertyType String -Force|Out-Null}
New-Item -Path $newKey -Force | Out-Null
$ps=Join-Path $env:WINDIR 'System32\WindowsPowerShell\v1.0\powershell.exe'
$values=@{DisplayName='栖屿 Qiyu';DisplayVersion=$pe.FileVersion;Publisher='栖屿';InstallLocation=$installDir;DisplayIcon="$exe,0";UninstallString=('"'+$ps+'" -NoProfile -ExecutionPolicy Bypass -File "'+$uninstaller+'"')}
foreach($name in $values.Keys){New-ItemProperty -Path $newKey -Name $name -Value $values[$name] -PropertyType String -Force | Out-Null}
foreach($name in @('NoModify','NoRepair')){New-ItemProperty -Path $newKey -Name $name -Value 1 -PropertyType DWord -Force | Out-Null}
Complete-BrandUpgrade $previous $installDir
$oldRunning=$previous -and (Get-Process jarvis -ErrorAction SilentlyContinue | Where-Object Path -eq (Join-Path $previous 'jarvis.exe'))
if(!$NoLaunch -and !$oldRunning){Start-Process -FilePath $exe -WorkingDirectory $installDir -WindowStyle Hidden}
Write-Output "栖屿 $($pe.FileVersion) 已安装：$exe"
if($oldRunning){Write-Output '从托盘退出旧版后，双击「栖屿」即可启用新版。'}
