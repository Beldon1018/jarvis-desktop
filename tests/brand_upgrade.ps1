# Exercise ownership checks without touching the user's real installation, startup or shortcuts.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '..\installer\brand-upgrade.ps1')
$root=Join-Path (Join-Path $PSScriptRoot '..\target') ('brand-upgrade-'+[guid]::NewGuid().ToString('N'))
$reg='HKCU:\Software\QiyuBrandTest-'+[guid]::NewGuid().ToString('N')
$oldKey="$reg\Old"; $newKey="$reg\New"; $runKey="$reg\Run"; $approvedKey="$reg\Approved"
function Get-BrandLinks([string]$name) {foreach($suffix in 'desktop','start','settings','diagnostics'){Join-Path $root "$name-$suffix.lnk"}}
function Register-Fixture([string]$key,[string]$brand,[string]$english,[string]$filename){
    $dir=(New-Item -ItemType Directory -Path (Join-Path $root $english)).FullName
    $source=Join-Path $dir 'fixture.cs';$exe=Join-Path $dir $filename
    "using System.Reflection; [assembly: AssemblyProduct(`"$brand $english`")] class App { static void Main() {} }" | Set-Content $source -Encoding utf8
    & (Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe') /nologo /target:winexe "/out:$exe" $source
    if($LASTEXITCODE){throw 'fixture compilation failed'}
    New-Item -Path $key -Force | Out-Null
    foreach($p in @{DisplayName="$brand $english";Publisher=$brand;InstallLocation=$dir}.GetEnumerator()){New-ItemProperty -LiteralPath $key -Name $p.Key -Value $p.Value | Out-Null}
    $dir
}
New-Item -ItemType Directory -Force -Path $root | Out-Null
try{
    $old=Register-Fixture $oldKey '贾维斯' Jarvis 'jarvis.exe';$new=Register-Fixture $newKey '栖屿' Qiyu 'qiyu.exe'
    $oldExe=Join-Path $old 'jarvis.exe';$newExe=Join-Path $new 'qiyu.exe'
    $links=Get-BrandLinks '贾维斯';$shell=New-Object -ComObject WScript.Shell
    foreach($i in 0,1){$link=$shell.CreateShortcut($links[$i]);$link.TargetPath=if($i -eq 0){$oldExe}else{$newExe};$link.Save()}
    New-Item -Path $runKey,$approvedKey -Force | Out-Null
    New-ItemProperty -LiteralPath $runKey -Name Jarvis -Value ('"'+$oldExe+'"') | Out-Null
    New-ItemProperty -LiteralPath $approvedKey -Name Jarvis -PropertyType Binary -Value ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0)) | Out-Null
    if(!(Test-OwnedRun Jarvis $oldExe) -or (Test-AutostartAllowed Jarvis)){throw 'disabled startup preference was lost'}
    Set-ItemProperty -LiteralPath $oldKey -Name Publisher -Value 'other'
    Complete-BrandUpgrade $old $new
    if(!(Test-LinkTarget $links[0] $oldExe) -or !(Test-Path $oldKey)){throw 'foreign registration was modified'}
    Set-ItemProperty -LiteralPath $oldKey -Name Publisher -Value '贾维斯'
    Assert-BrandTarget $new
    Complete-BrandUpgrade $old $new
    if((Test-Path $oldKey) -or (Test-Path -LiteralPath $links[0]) -or (Test-OwnedRun Jarvis $oldExe)){throw 'owned legacy entries survived migration'}
    if(!(Test-LinkTarget $links[1] $newExe) -or !(Test-Path -LiteralPath $oldExe) -or !(Test-Path $newKey)){throw 'a foreign shortcut or the rollback executable was removed'}
    '通过：旧版归属校验、系统禁用自启、只迁移匹配的入口、保留回退程序。'
}finally{
    foreach($key in @($oldKey,$newKey,$runKey,$approvedKey,$reg)){if(Test-Path -LiteralPath $key){Remove-Item -LiteralPath $key}}
}
