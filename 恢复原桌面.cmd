@echo off
chcp 65001 >nul
echo 正在退出 DeskBox 并恢复 Windows 原生桌面图标...
if exist "%~dp0DeskBox.exe" (
    "%~dp0DeskBox.exe" --restore
)
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ErrorActionPreference='SilentlyContinue';" ^
  "Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Name HideIcons -Value 0 -Type DWord;" ^
  "Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class DeskFix { [DllImport(\"user32.dll\")] public static extern IntPtr FindWindow(string c, string n); [DllImport(\"user32.dll\")] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string n); [DllImport(\"user32.dll\")] public static extern bool IsWindowVisible(IntPtr h); [DllImport(\"user32.dll\")] public static extern IntPtr SendMessage(IntPtr h, int m, IntPtr w, IntPtr l); [DllImport(\"user32.dll\")] public static extern bool ShowWindow(IntPtr h, int s); public delegate bool EnumProc(IntPtr h, IntPtr l); [DllImport(\"user32.dll\")] public static extern bool EnumWindows(EnumProc f, IntPtr l); }';" ^
  "$pm=[DeskFix]::FindWindow('Progman',$null);" ^
  "$dv=[DeskFix]::FindWindowEx($pm,[IntPtr]::Zero,'SHELLDLL_DefView',$null);" ^
  "if($dv -eq [IntPtr]::Zero){ [DeskFix]::EnumWindows({ param($h,$l) $c=[DeskFix]::FindWindowEx($h,[IntPtr]::Zero,'SHELLDLL_DefView',$null); if($c -ne [IntPtr]::Zero){ $script:dv=$c; return $false }; return $true }, [IntPtr]::Zero) | Out-Null };" ^
  "if($dv -ne [IntPtr]::Zero){ $lv=[DeskFix]::FindWindowEx($dv,[IntPtr]::Zero,'SysListView32',$null); if($lv -ne [IntPtr]::Zero -and -not [DeskFix]::IsWindowVisible($lv)){ [DeskFix]::SendMessage($dv,0x0111,[IntPtr]0x7402,[IntPtr]::Zero) | Out-Null; if(-not [DeskFix]::IsWindowVisible($lv)){ [DeskFix]::ShowWindow($lv,5) | Out-Null } } };"
echo 已恢复原桌面！如果个别情况下图标仍未刷新，请按 F5 或重启资源管理器。
timeout /t 2 >nul
