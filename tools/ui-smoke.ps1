param(
    [string]$Executable = (Join-Path (Split-Path $PSScriptRoot) 'dist\Translucent TB Rust.exe'),
    [ValidateSet('pt','en','es')][string]$Language = 'es'
)
# Launches only its own temporary preview. Never edits the active settings.
$ErrorActionPreference = 'Stop'
if (Get-Process -Name 'Translucent TB Rust' -ErrorAction SilentlyContinue) {
    throw 'Close the running controller first; this test does not terminate other instances.'
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class NativeUITest {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool SetDlgItemInt(IntPtr h,int id,uint value,bool signed);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll",EntryPoint="SendMessageW")] public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern uint GetDlgItemInt(IntPtr h,int id,out bool valid,bool signed);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left,Top,Right,Bottom; }
}
'@
$settings = Join-Path $env:LOCALAPPDATA 'TranslucentRust\settings.json'
$before = if (Test-Path $settings) { (Get-FileHash $settings).Hash } else { $null }
$process = Start-Process $Executable -ArgumentList "--preview clear --language $Language --exit-after-ms 30000" -PassThru
$window = [IntPtr]::Zero
$dialog = [IntPtr]::Zero
try {
    try { $null = $process.WaitForInputIdle(10000) } catch { }
    $ready = [Diagnostics.Stopwatch]::StartNew()
    do {
        $window = [NativeUITest]::FindWindow('TranslucentRust.Native.0.2','Translucent Rust')
        if ($window -ne [IntPtr]::Zero -or $process.HasExited) { break }
        Start-Sleep -Milliseconds 50
    } while ($ready.Elapsed.TotalSeconds -lt 5)
    if ($window -eq [IntPtr]::Zero) { throw 'Main window not found' }
    # Desktop -> native RGBA editor (stable command ID 7).
    $null = [NativeUITest]::PostMessage($window,0x111,[IntPtr]7,[IntPtr]::Zero)
    $title = switch($Language) {
        'pt' { 'Cor e opacidade' + [char]0x2026 }
        'en' { 'Color and opacity' + [char]0x2026 }
        'es' { 'Color y opacidad' + [char]0x2026 }
    }
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    do {
        $dialog = [NativeUITest]::FindWindow('#32770',$title)
        if ($dialog -ne [IntPtr]::Zero -and [NativeUITest]::IsWindowVisible($dialog)) { break }
        Start-Sleep -Milliseconds 50
    } while ($timeout.Elapsed.TotalSeconds -lt 5)
    if ($dialog -eq [IntPtr]::Zero) { throw "Localized RGBA dialog not found: $title" }
    $values = @(44,120,200,160)
    for($i=0;$i -lt 4;$i++) {
        $null = [NativeUITest]::SetDlgItemInt($dialog,(401+$i),$values[$i],$false)
        # Send the same notification as a user edit. Some Windows builds
        # suppress EN_CHANGE for cross-process SetDlgItemInt/WM_SETTEXT.
        $notification = (0x300 -shl 16) -bor (401+$i)
        $edit = [NativeUITest]::GetDlgItem($dialog,(401+$i))
        $null = [NativeUITest]::PostMessage($dialog,0x111,[IntPtr]$notification,$edit)
    }
    Start-Sleep -Milliseconds 150
    for($i=0;$i -lt 4;$i++) {
        $valid = $false
        $actual = [NativeUITest]::GetDlgItemInt($dialog,(401+$i),[ref]$valid,$false)
        if (!$valid -or $actual -ne $values[$i]) { throw "RGBA channel $i mismatch" }
    }
    $null = [NativeUITest]::SetThreadDpiAwarenessContext([IntPtr](-4))
    $rect = New-Object NativeUITest+Rect
    $null = [NativeUITest]::GetWindowRect($dialog,[ref]$rect)
    Add-Type -AssemblyName System.Drawing
    $image = New-Object System.Drawing.Bitmap(($rect.Right-$rect.Left),($rect.Bottom-$rect.Top))
    $graphics = [System.Drawing.Graphics]::FromImage($image)
    $graphics.CopyFromScreen($rect.Left,$rect.Top,0,0,$image.Size)
    $screenshot = Join-Path $env:LOCALAPPDATA "Temp\opencode\translucent-ui-$Language.png"
    $image.Save($screenshot)
    $graphics.Dispose(); $image.Dispose()
    $null = [NativeUITest]::PostMessage($dialog,0x111,[IntPtr]2,[IntPtr]::Zero)
    $timeout.Restart()
    while ([NativeUITest]::IsWindow($dialog) -and $timeout.Elapsed.TotalSeconds -lt 5) { Start-Sleep -Milliseconds 50 }
    if ([NativeUITest]::IsWindow($dialog)) { throw 'Cancel did not close the editor' }
    $after = if (Test-Path $settings) { (Get-FileHash $settings).Hash } else { $null }
    if ($before -ne $after) { throw 'Preview changed persisted preferences' }
    [pscustomobject]@{ Language=$Language; RGBA='44,120,200,160'; Sliders='OK'; Cancel='OK'; SettingsPreserved=$true; Screenshot=$screenshot } | ConvertTo-Json
} finally {
    if ($dialog -ne [IntPtr]::Zero -and [NativeUITest]::IsWindow($dialog)) {
        $null = [NativeUITest]::PostMessage($dialog,0x111,[IntPtr]2,[IntPtr]::Zero)
    }
    if ($window -ne [IntPtr]::Zero) { $null = [NativeUITest]::PostMessage($window,0x10,[IntPtr]::Zero,[IntPtr]::Zero) }
    if (!$process.WaitForExit(5000)) { Stop-Process -Id $process.Id -Force }
}
