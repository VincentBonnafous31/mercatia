param(
    [Parameter(Mandatory)] [string]$Directory,
    [Parameter(Mandatory)] [string]$PresentMon,
    [ValidateRange(30, 1800)] [int]$TimeoutSeconds = 1350
)
$ErrorActionPreference = 'Stop'
$mercatiaOutput = (Resolve-Path -LiteralPath $Directory).Path
$mercatiaInstrument = (Resolve-Path -LiteralPath $PresentMon).Path
$mercatiaCsv = Join-Path $mercatiaOutput 'presentmon.csv'
$mercatiaReady = Join-Path $mercatiaOutput 'etw-ready.json'
$mercatiaDone = Join-Path $mercatiaOutput 'application-closed'
$mercatiaStatus = Join-Path $mercatiaOutput 'etw-status.json'
$mercatiaSession = 'MercatiaS5-' + [guid]::NewGuid().ToString('N')
foreach ($mercatiaPath in @($mercatiaCsv, $mercatiaReady, $mercatiaDone, $mercatiaStatus)) {
    if (Test-Path -LiteralPath $mercatiaPath) { throw "Capture output already exists: $mercatiaPath" }
}

Add-Type @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class MercatiaTraceStatus {
    [StructLayout(LayoutKind.Sequential)]
    private struct Header {
        public uint Size, Provider;
        public ulong Context;
        public long Timestamp;
        public Guid Guid;
        public uint ClientContext, Flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Properties {
        public Header Header;
        public uint BufferSize, MinimumBuffers, MaximumBuffers, MaximumFileSize;
        public uint Mode, FlushTimer, EnableFlags;
        public int AgeLimit;
        public uint NumberOfBuffers, FreeBuffers, EventsLost, BuffersWritten, LogBuffersLost, RealTimeBuffersLost;
        public IntPtr LoggerThreadId;
        public uint LogFileNameOffset, LoggerNameOffset;
    }

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern uint ControlTraceW(ulong handle, string session, IntPtr properties, uint control);

    public static uint[] Read(string session, bool stop) {
        var properties = new Properties();
        int size = Marshal.SizeOf(typeof(Properties));
        properties.Header.Size = (uint)(size + 4096);
        properties.LoggerNameOffset = (uint)size;
        properties.LogFileNameOffset = (uint)(size + 2048);
        IntPtr storage = Marshal.AllocHGlobal((int)properties.Header.Size);
        try {
            Marshal.Copy(new byte[properties.Header.Size], 0, storage, (int)properties.Header.Size);
            Marshal.StructureToPtr(properties, storage, false);
            uint result = ControlTraceW(0, session, storage, stop ? 1u : 0u);
            if (result != 0) throw new Win32Exception((int)result);
            properties = (Properties)Marshal.PtrToStructure(storage, typeof(Properties));
            return new[] { properties.EventsLost, properties.LogBuffersLost, properties.RealTimeBuffersLost };
        } finally {
            Marshal.FreeHGlobal(storage);
        }
    }
}
'@

$mercatiaMonitorOptions = @{
    WindowStyle = 'Hidden'
    FilePath = $mercatiaInstrument
    ArgumentList = @('--process_name','mercatia-demo.exe','--session_name',$mercatiaSession,
        '--v1_metrics','--qpc_time','--no_console_stats','--output_file',('"{0}"' -f $mercatiaCsv))
    PassThru = $true
    RedirectStandardOutput = Join-Path $mercatiaOutput 'presentmon.stdout.log'
    RedirectStandardError = Join-Path $mercatiaOutput 'presentmon.stderr.log'
}
$mercatiaMonitor = Start-Process @mercatiaMonitorOptions
$mercatiaClock = [Diagnostics.Stopwatch]::StartNew()
$mercatiaStarted = $false
try {
    do {
        Start-Sleep -Milliseconds 200
        $mercatiaMonitor.Refresh()
        if ($mercatiaMonitor.HasExited) { throw "PresentMon exited with code $($mercatiaMonitor.ExitCode)" }
        try {
            $null = [MercatiaTraceStatus]::Read($mercatiaSession, $false)
            $mercatiaStarted = $true
        } catch {
            if ($mercatiaClock.Elapsed.TotalSeconds -ge 10) { throw }
        }
    } until ($mercatiaStarted)
    @{ session = $mercatiaSession } | ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath $mercatiaReady
    do {
        Start-Sleep -Milliseconds 500
        $mercatiaMonitor.Refresh()
        if ($mercatiaMonitor.HasExited) { throw "PresentMon exited before the application, code $($mercatiaMonitor.ExitCode)" }
    } until ((Test-Path -LiteralPath $mercatiaDone) -or $mercatiaClock.Elapsed.TotalSeconds -ge $TimeoutSeconds)
    if (-not (Test-Path -LiteralPath $mercatiaDone)) { throw 'Campaign exceeded the capture timeout' }
    Start-Sleep -Seconds 2
    $mercatiaLoss = [MercatiaTraceStatus]::Read($mercatiaSession, $true)
    $mercatiaStarted = $false
} finally {
    if ($mercatiaStarted) {
        try { $null = [MercatiaTraceStatus]::Read($mercatiaSession, $true) } catch { Write-Warning $_ }
    }
    if (-not $mercatiaMonitor.WaitForExit(10000)) { Stop-Process -InputObject $mercatiaMonitor }
    $mercatiaMonitor.WaitForExit()
}
@{
    session = $mercatiaSession
    capture = 'presentmon.csv'
    events_lost = $mercatiaLoss[0]
    log_buffers_lost = $mercatiaLoss[1]
    real_time_buffers_lost = $mercatiaLoss[2]
} | ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath "$mercatiaStatus.tmp"
Move-Item -LiteralPath "$mercatiaStatus.tmp" -Destination $mercatiaStatus
