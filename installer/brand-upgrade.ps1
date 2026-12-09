# Shared by the source installer and the native installer. Never run an old uninstall command.
param([ValidateSet('Library','Inspect','Validate','Finish')][string]$Mode='Library', [string]$StateFile, [string]$Directory, [string]$PreviousDirectory)
$oldKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Jarvis'
$newKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Qiyu'
$runKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approvedKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
function Get-OwnedInstall([bool]$Previous) {
    $key=if($Previous){$oldKey}else{$newKey}
    $entry=Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue
    if(!$entry -or !$entry.InstallLocation){return}
    $name,$product,$file=if($Previous){'贾维斯','贾维斯 Jarvis','jarvis.exe'}else{'栖屿','栖屿 Qiyu','qiyu.exe'}
    if($entry.DisplayName -cne $product -or $entry.Publisher -cne $name){return}
    if(![IO.Path]::IsPathRooted($entry.InstallLocation)){return}
    $dir=[IO.Path]::GetFullPath($entry.InstallLocation).TrimEnd('\'); $exe=Join-Path $dir $file
    if(!(Test-Path -LiteralPath $exe -PathType Leaf)){return}
    $pe=[Diagnostics.FileVersionInfo]::GetVersionInfo($exe)
    if($pe.ProductName -cne $product -or $pe.OriginalFilename -ine $file -or $dir -eq [IO.Path]::GetPathRoot($dir).TrimEnd('\')){return}
    $dir
}
function Get-BrandLinks([string]$name) {
    $desktop=[Environment]::GetFolderPath('DesktopDirectory'); $programs=[Environment]::GetFolderPath('Programs')
    @((Join-Path $desktop "$name.lnk"),(Join-Path $programs "$name.lnk"),(Join-Path $programs "${name}设置.lnk"),(Join-Path $programs "收集${name}诊断.lnk"))
}
function Test-LinkTarget([string]$path,[string]$exe) {
    if(!(Test-Path -LiteralPath $path -PathType Leaf)){return $false}
    $link=(New-Object -ComObject WScript.Shell).CreateShortcut($path)
    [string]::Equals($link.TargetPath,$exe,[StringComparison]::OrdinalIgnoreCase)
}
function Test-OwnedRun([string]$name,[string]$exe) {
    $cmd=(Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue).$name
    $cmd -and ($cmd -ieq $exe -or $cmd -ieq ('"'+$exe+'"'))
}
function Test-AutostartAllowed([string]$name) {
    $state=(Get-ItemProperty -LiteralPath $approvedKey -ErrorAction SilentlyContinue).$name
    !$state -or $state.Length -lt 1 -or ($state[0] -band 1) -eq 0
}
function Assert-BrandTarget([string]$dir) {
    if(![IO.Path]::IsPathRooted($dir) -or [IO.Path]::GetFullPath($dir).TrimEnd('\') -eq [IO.Path]::GetPathRoot($dir).TrimEnd('\')){throw '请选择独立的完整安装目录。'}
    $current=Get-OwnedInstall $false; $old=Get-OwnedInstall $true; $exe=Join-Path $dir 'qiyu.exe'
    if((Test-Path -LiteralPath $newKey) -and !$current){throw 'Qiyu 卸载项属于其他程序，已停止安装。'}
    if(Test-Path -LiteralPath $exe){$pe=[Diagnostics.FileVersionInfo]::GetVersionInfo($exe);if($pe.ProductName -cne '栖屿 Qiyu' -or $pe.OriginalFilename -ine 'qiyu.exe'){throw '安装位置已包含其他同名程序。'}}
    elseif($dir -ine $old -and (Test-Path -LiteralPath $dir) -and (Get-ChildItem -LiteralPath $dir -Force | Select-Object -First 1)){throw '请使用空文件夹，以免覆盖其他软件。'}
    foreach($p in (Get-BrandLinks '栖屿')){if((Test-Path -LiteralPath $p) -and !(Test-LinkTarget $p $exe) -and !($current -and (Test-LinkTarget $p (Join-Path $current 'qiyu.exe')))){throw "存在不属于本程序的快捷方式：$p"}}
    $run=(Get-ItemProperty -LiteralPath $runKey -ErrorAction SilentlyContinue).Qiyu
    if($run -and !(Test-OwnedRun Qiyu $exe) -and !($current -and (Test-OwnedRun Qiyu (Join-Path $current 'qiyu.exe')))){throw 'Qiyu 自启项属于其他程序。'}
}
function Complete-BrandUpgrade([string]$expected,[string]$newDir) {
    $old=Get-OwnedInstall $true
    if(!$expected -or !$old -or $old -ine $expected -or (Get-OwnedInstall $false) -ine $newDir){return}
    $exe=Join-Path $old 'jarvis.exe'
    foreach($path in (Get-BrandLinks '贾维斯')) {if(Test-LinkTarget $path $exe){Remove-Item -LiteralPath $path}}
    if(Test-OwnedRun 'Jarvis' $exe){Remove-ItemProperty -LiteralPath $runKey -Name Jarvis}
    # No deletion of old executables, user profiles, credentials or unrelated registry subkeys.
    if((Get-Item -LiteralPath $oldKey).SubKeyCount -eq 0){Remove-Item -LiteralPath $oldKey}
}
if($Mode -ne 'Library'){
    $ErrorActionPreference='Stop'
    switch($Mode){
        Inspect {
            $old=Get-OwnedInstall $true
            $desktop=$false; $start=$false
            if($old){$exe=Join-Path $old 'jarvis.exe'; $desktop=Test-LinkTarget (Get-BrandLinks '贾维斯')[0] $exe; $start=(Test-OwnedRun Jarvis $exe) -and (Test-AutostartAllowed Jarvis)}
            [IO.File]::WriteAllLines($StateFile,@('[upgrade]',"dir=$old",('desktop='+[int]$desktop),('autostart='+[int]$start)),[Text.Encoding]::Unicode)
        }
        Validate { Assert-BrandTarget $Directory }
        Finish { Complete-BrandUpgrade $PreviousDirectory $Directory }
    }
}
