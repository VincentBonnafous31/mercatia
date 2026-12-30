param(
    [Parameter(Mandatory)][ValidateSet('ridge','precision')] [string]$Case,
    [Parameter(Mandatory)][ValidateSet('standalone','integrated')] [string]$HostKind,
    [string]$Root = 'target/us2/t028'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class MercatiaReplay {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point point);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr window, ref Point point);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
'@

$mercatiaData = (Resolve-Path (Join-Path $Root $Case)).Path
$mercatiaReference = Get-Content -Raw (Join-Path $mercatiaData 'replay.json') | ConvertFrom-Json
$mercatiaOrbit = ($mercatiaReference.orbit | ForEach-Object {
    ([double]$_).ToString('R', [Globalization.CultureInfo]::InvariantCulture)
}) -join ','
$mercatiaCache = Join-Path (Resolve-Path $Root).Path "$Case-cache"
$mercatiaEvidence = Join-Path (Resolve-Path $Root).Path "$Case-$HostKind"
$mercatiaLog = "$mercatiaEvidence.stdout.log"
$mercatiaArgs = '--data "{0}" --cache "{1}" --orbit {2} --trace-picks' -f $mercatiaData,$mercatiaCache,$mercatiaOrbit
if ($HostKind -eq 'integrated') {
    $mercatiaBinary = 'target/debug/mercatia-demo.exe'
    $mercatiaArgs = "view --height 785 $mercatiaArgs"
    $mercatiaTop = 65
} else {
    $mercatiaBinary = 'target/debug/mercatia-standalone.exe'
    $mercatiaTop = 0
}

function Assert-MercatiaForeground {
    if ([MercatiaReplay]::GetForegroundWindow() -ne $mercatiaWindow) {
        throw "Mercatia must stay in the foreground during replay (expected $mercatiaWindow, got $([MercatiaReplay]::GetForegroundWindow()))"
    }
}

function Move-MercatiaPointer([int]$X, [int]$Y) {
    Assert-MercatiaForeground
    if (-not [MercatiaReplay]::SetCursorPos($mercatiaOrigin.X + $X, $mercatiaOrigin.Y + $Y + $mercatiaTop)) {
        throw 'Could not move the pointer'
    }
}

function Read-MercatiaGlobe {
    Assert-MercatiaForeground
    $mercatiaBitmap = [Drawing.Bitmap]::new(1280,720)
    $mercatiaGraphics = [Drawing.Graphics]::FromImage($mercatiaBitmap)
    try {
        $mercatiaGraphics.CopyFromScreen($mercatiaOrigin.X,$mercatiaOrigin.Y + $mercatiaTop,0,0,$mercatiaBitmap.Size)
        return $mercatiaBitmap
    } catch {
        $mercatiaBitmap.Dispose()
        throw
    } finally {
        $mercatiaGraphics.Dispose()
    }
}

$mercatiaBefore = New-Object MercatiaReplay+Point
$mercatiaSaved = [MercatiaReplay]::GetCursorPos([ref]$mercatiaBefore)
$mercatiaApp = Start-Process -FilePath $mercatiaBinary -ArgumentList $mercatiaArgs -WindowStyle Normal -PassThru -RedirectStandardOutput $mercatiaLog -RedirectStandardError "$mercatiaEvidence.stderr.log"
$mercatiaWindow = [IntPtr]::Zero
try {
    $mercatiaWatch = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $mercatiaApp.Refresh()
        if ($mercatiaApp.HasExited) { throw "Mercatia exited with $($mercatiaApp.ExitCode)" }
        $mercatiaWindow = $mercatiaApp.MainWindowHandle
    } while (($mercatiaWindow -eq 0 -or $mercatiaApp.MainWindowTitle -notmatch '^Mercatia') -and $mercatiaWatch.Elapsed.TotalSeconds -lt 20)
    if ($mercatiaWindow -eq 0) { throw 'Mercatia window not found' }
    Write-Output "Mercatia PID $($mercatiaApp.Id), window $mercatiaWindow, title $($mercatiaApp.MainWindowTitle)"
    [MercatiaReplay]::ShowWindowAsync($mercatiaWindow,9) | Out-Null
    $mercatiaActivator = New-Object -ComObject WScript.Shell
    $mercatiaWatch.Restart()
    do {
        [MercatiaReplay]::SetForegroundWindow($mercatiaWindow) | Out-Null
        if ([MercatiaReplay]::GetForegroundWindow() -ne $mercatiaWindow) {
            $mercatiaActivator.AppActivate($mercatiaApp.Id) | Out-Null
        }
        Start-Sleep -Milliseconds 400
    } while ([MercatiaReplay]::GetForegroundWindow() -ne $mercatiaWindow -and $mercatiaWatch.Elapsed.TotalSeconds -lt 12)
    Assert-MercatiaForeground
    $mercatiaOrigin = New-Object MercatiaReplay+Point
    $mercatiaRect = New-Object MercatiaReplay+Rect
    if (-not [MercatiaReplay]::ClientToScreen($mercatiaWindow,[ref]$mercatiaOrigin) -or
        -not [MercatiaReplay]::GetClientRect($mercatiaWindow,[ref]$mercatiaRect) -or
        $mercatiaRect.Right -ne 1280 -or $mercatiaRect.Bottom -ne (720 + $mercatiaTop)) {
        throw "Unexpected client size $($mercatiaRect.Right) x $($mercatiaRect.Bottom)"
    }
    $mercatiaIdleY = if ($HostKind -eq 'integrated') { 10 - $mercatiaTop } else { 10 }
    Move-MercatiaPointer 10 $mercatiaIdleY
    $mercatiaWatch.Restart()
    do {
        Start-Sleep -Milliseconds 500
        $mercatiaBitmap = Read-MercatiaGlobe
        $mercatiaMark = $mercatiaReference.markers[0].pixel
        $mercatiaColor = $mercatiaBitmap.GetPixel([Math]::Floor($mercatiaMark[0]), [Math]::Floor($mercatiaMark[1]))
        $mercatiaReady = $mercatiaColor.R -gt 240 -and $mercatiaColor.G -gt 190 -and $mercatiaColor.B -lt 65
        if ($mercatiaReady -or $mercatiaWatch.Elapsed.TotalSeconds -ge 60) {
            $mercatiaBitmap.Save("$mercatiaEvidence-baseline.png")
        }
        $mercatiaBitmap.Dispose()
    } while (-not $mercatiaReady -and $mercatiaWatch.Elapsed.TotalSeconds -lt 60)
    if (-not $mercatiaReady) { throw 'Control objects were not visible' }

    $mercatiaPickCount = 0
    foreach ($mercatiaMark in $mercatiaReference.markers) {
        $mercatiaX = [Math]::Floor($mercatiaMark.pixel[0])
        $mercatiaY = [Math]::Floor($mercatiaMark.pixel[1])
        Move-MercatiaPointer $mercatiaX $mercatiaY
        Start-Sleep -Milliseconds 250
        Assert-MercatiaForeground
        [MercatiaReplay]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
        Start-Sleep -Milliseconds 120
        [MercatiaReplay]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
        $mercatiaPickCount++
        $mercatiaWatch.Restart()
        do {
            Start-Sleep -Milliseconds 150
            $mercatiaPicks = @(Get-Content $mercatiaLog | Where-Object { $_ -like 'pick,*' })
        } while ($mercatiaPicks.Count -lt $mercatiaPickCount -and $mercatiaWatch.Elapsed.TotalSeconds -lt 4)
        if ($mercatiaPicks.Count -ne $mercatiaPickCount) { throw "Missing or duplicate click at $mercatiaX,$mercatiaY" }
        Write-Output $mercatiaPicks[-1]
    }
    $mercatiaBitmap = Read-MercatiaGlobe
    try { $mercatiaBitmap.Save("$mercatiaEvidence-final.png") } finally { $mercatiaBitmap.Dispose() }
} finally {
    if ($mercatiaSaved) { [MercatiaReplay]::SetCursorPos($mercatiaBefore.X,$mercatiaBefore.Y) | Out-Null }
    if (-not $mercatiaApp.HasExited) {
        [MercatiaReplay]::PostMessage($mercatiaWindow,0x0010,0,0) | Out-Null
        if (-not $mercatiaApp.WaitForExit(5000)) { Stop-Process -InputObject $mercatiaApp }
    }
}
