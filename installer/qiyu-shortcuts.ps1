# Native Unicode shortcuts for both installers, on any Windows system code page.
param([string]$RemoveForTarget, [string]$ShortcutBrand = '栖屿')

function Initialize-QiyuShellLink {
    if ('Qiyu.Installer.ShellLink' -as [type]) { return }
    Add-Type -ErrorAction Stop -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;

namespace Qiyu.Installer {
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")]
    internal class ShellLinkClass { }

    // IShellLinkW vtable, in ShObjIdl_core.h order. Never call Resolve or execute a target.
    [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    internal interface IShellLinkW {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int size, IntPtr findData, uint flags);
        void GetIDList(out IntPtr idList);
        void SetIDList(IntPtr idList);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder text, int size);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string text);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int size);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string path);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder args, int size);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string args);
        void GetHotkey(out ushort hotkey);
        void SetHotkey(ushort hotkey);
        void GetShowCmd(out int command);
        void SetShowCmd(int command);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int size, out int index);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string path, int index);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
        void Resolve(IntPtr window, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string path);
    }

    public static class ShellLink {
        public static string ReadTarget(string file) {
            var link = (IShellLinkW)new ShellLinkClass();
            try {
                ((IPersistFile)link).Load(file, 0); // STGM_READ
                var path = new StringBuilder(32768);
                link.GetPath(path, path.Capacity, IntPtr.Zero, 0);
                return path.ToString();
            } finally { Marshal.FinalReleaseComObject(link); }
        }

        public static void Write(string file, string target, string arguments, string description) {
            var link = (IShellLinkW)new ShellLinkClass();
            try {
                link.SetPath(target);
                link.SetWorkingDirectory(Path.GetDirectoryName(target));
                link.SetArguments(arguments);
                link.SetIconLocation(target, 0);
                link.SetDescription(description);
                ((IPersistFile)link).Save(file, true);
            } finally { Marshal.FinalReleaseComObject(link); }
        }
    }
}
'@
}

function Get-BrandLinks([string]$Name) {
    $desktop = [Environment]::GetFolderPath('DesktopDirectory')
    $programs = [Environment]::GetFolderPath('Programs')
    @((Join-Path $desktop "$Name.lnk"), (Join-Path $programs "$Name.lnk"),
      (Join-Path $programs "${Name}设置.lnk"), (Join-Path $programs "收集${Name}诊断.lnk"))
}

function Test-LinkTarget([string]$Path, [string]$Exe) {
    if (!$Exe -or !(Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
    Initialize-QiyuShellLink
    try { return [string]::Equals([Qiyu.Installer.ShellLink]::ReadTarget($Path), $Exe, [StringComparison]::OrdinalIgnoreCase) }
    catch { return $false } # An unreadable or malformed shortcut is never ours to overwrite or delete.
}

function Set-QiyuShortcut([string]$Path, [string]$Exe, [string]$Arguments = '') {
    Initialize-QiyuShellLink
    [Qiyu.Installer.ShellLink]::Write($Path, $Exe, $Arguments, '栖屿 Qiyu')
}

function Remove-OwnedBrandLinks([string]$Name, [string]$Exe) {
    foreach ($path in (Get-BrandLinks $Name)) {
        if (Test-LinkTarget $path $Exe) { Remove-Item -LiteralPath $path -ErrorAction Stop }
    }
}

if ($RemoveForTarget) { Remove-OwnedBrandLinks $ShortcutBrand $RemoveForTarget }
