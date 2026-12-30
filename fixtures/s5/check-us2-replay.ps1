param(
    [string]$Root = 'target/us2/t028',
    [ValidateSet('ridge','precision')] [string[]]$Case = @('ridge','precision'),
    [ValidateSet('standalone','integrated')] [string[]]$HostKind = @('standalone','integrated')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture

function Write-MercatiaAnnotation($Prefix, $Reference) {
    $mercatiaImage = [Convert]::ToBase64String([IO.File]::ReadAllBytes((Resolve-Path "$Prefix-baseline.png").Path))
    $mercatiaSvg = @(
        '<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720" viewBox="0 0 1280 720">',
        ('<image href="data:image/png;base64,{0}" width="1280" height="720"/>' -f $mercatiaImage),
        '<g font-family="sans-serif" font-size="15" paint-order="stroke" stroke="#18181b" stroke-width="4" fill="white">'
    )
    foreach ($marker in $Reference.markers) {
        $x = [Math]::Floor($marker.pixel[0]) + 0.5
        $y = [Math]::Floor($marker.pixel[1]) + 0.5
        $label = if ($null -eq $marker.id) { 'Occlusion' } else { "ID $($marker.id)" }
        $mercatiaSvg += '<circle cx="{0}" cy="{1}" r="12" fill="none" stroke="white" stroke-width="1.5"/>' -f $x,$y
        $mercatiaSvg += '<text x="{0}" y="{1}">{2}</text>' -f ($x+15),($y-12),$label
    }
    foreach ($edge in $Reference.edges) {
        $x = $edge.pixel[0]
        $y = $edge.pixel[1]
        $mercatiaSvg += '<path d="M {0} {1} h 14 M {2} {3} v 14" stroke="#fafafa" stroke-width="1"/>' -f ($x-7),$y,$x,($y-7)
    }
    $mercatiaSvg += '</g></svg>'
    Set-Content -Encoding UTF8 "$Prefix-annotated.svg" $mercatiaSvg
}

function Test-MercatiaPolygon($Pixel) {
    $Pixel.R -gt 240 -and $Pixel.G -ge 195 -and $Pixel.G -le 210 -and $Pixel.B -lt 65
}

function Test-MercatiaLine($Pixel) {
    $Pixel.R -lt 60 -and $Pixel.G -gt 220 -and $Pixel.B -ge 120 -and $Pixel.B -le 135
}

function Get-MercatiaEastNorth([double]$Lon, [double]$Lat, [double]$Height) {
    $mercatiaA = 6378137.0
    $mercatiaFlattening = 1.0 / 298.257223563
    $mercatiaE2 = $mercatiaFlattening * (2 - $mercatiaFlattening)
    $mercatiaLambda = $Lon * [Math]::PI / 180
    $mercatiaPhi = $Lat * [Math]::PI / 180
    $mercatiaSinPhi = [Math]::Sin($mercatiaPhi)
    $mercatiaN = $mercatiaA / [Math]::Sqrt(1 - $mercatiaE2 * $mercatiaSinPhi * $mercatiaSinPhi)
    return @(
        (($mercatiaN + $Height) * [Math]::Cos($mercatiaPhi) * [Math]::Sin($mercatiaLambda)),
        (($mercatiaN * (1 - $mercatiaE2) + $Height) * $mercatiaSinPhi)
    )
}

$mercatiaResults = @()
foreach ($mercatiaCase in $Case) {
    $mercatiaRef = Get-Content -Raw (Join-Path $Root "$mercatiaCase/replay.json") | ConvertFrom-Json
    foreach ($mercatiaHost in $HostKind) {
        $mercatiaPrefix = Join-Path $Root "$mercatiaCase-$mercatiaHost"
        $mercatiaPicks = @(Get-Content "$mercatiaPrefix.stdout.log" | Where-Object { $_ -like 'pick,*' })
        if ($mercatiaPicks.Count -ne $mercatiaRef.markers.Count) { throw "Unexpected number of clicks in $mercatiaPrefix" }
        $mercatiaBitmap = [Drawing.Bitmap]::new((Resolve-Path "$mercatiaPrefix-baseline.png").Path)
        $mercatiaMaxSelection = 0.0
        $mercatiaMaxRaster = 0.0
        try {
            if ($mercatiaBitmap.Width -ne 1280 -or $mercatiaBitmap.Height -ne 720) { throw "Unexpected image size in $mercatiaPrefix" }
            for ($mercatiaI=0; $mercatiaI -lt $mercatiaRef.markers.Count; $mercatiaI++) {
                $mercatiaMark = $mercatiaRef.markers[$mercatiaI]
                $mercatiaParts = $mercatiaPicks[$mercatiaI] -split ','
                $mercatiaExpected = if ($null -eq $mercatiaMark.id) { '-' } else { [string]$mercatiaMark.id }
                $mercatiaX = [int][Math]::Floor($mercatiaMark.pixel[0])
                $mercatiaY = [int][Math]::Floor($mercatiaMark.pixel[1])
                if ($mercatiaParts[1] -ne '1280' -or $mercatiaParts[2] -ne '720' -or
                    [double]$mercatiaParts[3] -ne $mercatiaX -or [double]$mercatiaParts[4] -ne $mercatiaY -or
                    $mercatiaParts[5] -ne $mercatiaExpected -or $mercatiaParts[6] -ne 'Available') {
                    throw "Wrong click at $mercatiaX,$mercatiaY in ${mercatiaPrefix}: $($mercatiaPicks[$mercatiaI]) expected $mercatiaExpected"
                }
                if ($mercatiaCase -eq 'ridge') {
                    if ($mercatiaExpected -eq '-') {
                        $mercatiaPixel = $mercatiaBitmap.GetPixel($mercatiaX,$mercatiaY)
                        if ([double]$mercatiaParts[7] -ge $mercatiaRef.orbit[0] -or
                            (Test-MercatiaPolygon $mercatiaPixel) -or (Test-MercatiaLine $mercatiaPixel) -or
                            $mercatiaPixel.R -gt 110) {
                            throw "Far-side witness is not occluded in $mercatiaPrefix"
                        }
                    }
                    continue
                }
                $mercatiaActual = Get-MercatiaEastNorth $mercatiaParts[7] $mercatiaParts[8] $mercatiaParts[9]
                $mercatiaEastError = $mercatiaActual[0] - $mercatiaMark.ecef_m[1]
                $mercatiaNorthError = $mercatiaActual[1] - $mercatiaMark.ecef_m[2]
                $mercatiaError = [Math]::Sqrt($mercatiaEastError*$mercatiaEastError + $mercatiaNorthError*$mercatiaNorthError)
                $mercatiaMaxSelection = [Math]::Max($mercatiaMaxSelection, $mercatiaError)
                if ($mercatiaError -gt 0.10) { throw "Selection error $mercatiaError m at marker $($mercatiaMark.id) in $mercatiaPrefix" }
                $mercatiaN = $mercatiaSX = $mercatiaSY = 0.0
                for ($y=$mercatiaY-10; $y -le $mercatiaY+10; $y++) {
                    for ($x=$mercatiaX-10; $x -le $mercatiaX+10; $x++) {
                        $color = $mercatiaBitmap.GetPixel($x,$y)
                        if (($color.R -gt 200) -or ($color.G -gt 180) -or ($color.B -gt 180)) {
                            $mercatiaN++
                            $mercatiaSX += $x + 0.5
                            $mercatiaSY += $y + 0.5
                        }
                    }
                }
                if ($mercatiaN -lt 49) { throw "Incomplete marker $($mercatiaMark.id) in $mercatiaPrefix" }
                $mercatiaDX = $mercatiaSX/$mercatiaN - $mercatiaMark.pixel[0]
                $mercatiaDY = $mercatiaSY/$mercatiaN - $mercatiaMark.pixel[1]
                $mercatiaMaxRaster = [Math]::Max($mercatiaMaxRaster, [Math]::Sqrt($mercatiaDX*$mercatiaDX + $mercatiaDY*$mercatiaDY))
            }
            if ($mercatiaCase -eq 'ridge') {
                foreach ($edge in $mercatiaRef.edges) {
                    $cx = [int][Math]::Floor($edge.pixel[0])
                    $y = [int][Math]::Floor($edge.pixel[1])
                    if ($edge.role -eq 'line') {
                        $positions = @(($cx-12)..($cx+12) | Where-Object { Test-MercatiaLine ($mercatiaBitmap.GetPixel($_,$y)) })
                        if ($positions.Count -eq 0) { throw "Missing line at $cx,$y in $mercatiaPrefix" }
                        $measured = ($positions[0] + $positions[-1])/2.0 + 0.5
                    } else {
                        $positions = @(($cx-3)..($cx+3) | Where-Object {
                            $left = Test-MercatiaPolygon ($mercatiaBitmap.GetPixel($_-1,$y))
                            $right = Test-MercatiaPolygon ($mercatiaBitmap.GetPixel($_,$y))
                            if ($edge.role -eq 'left') { -not $left -and $right } else { $left -and -not $right }
                        } | Sort-Object { [Math]::Abs($_ - $edge.pixel[0]) })
                        if ($positions.Count -eq 0) { throw "Missing polygon edge at $cx,$y in $mercatiaPrefix" }
                        $measured = $positions[0]
                    }
                    $mercatiaMaxRaster = [Math]::Max($mercatiaMaxRaster, [Math]::Abs($measured - $edge.pixel[0]))
                }
            }
            if ($mercatiaMaxRaster -gt 1.0) { throw "Raster difference $mercatiaMaxRaster px in $mercatiaPrefix" }
        } finally {
            $mercatiaBitmap.Dispose()
        }
        Write-MercatiaAnnotation $mercatiaPrefix $mercatiaRef
        $mercatiaResults += [pscustomobject]@{
            Case = $mercatiaCase
            HostKind = $mercatiaHost
            Picks = $mercatiaPicks.Count
            MaxSelectionM = if ($mercatiaCase -eq 'precision') { [Math]::Round($mercatiaMaxSelection, 9) } else { $null }
            MaxRasterPx = [Math]::Round($mercatiaMaxRaster, 6)
        }
    }
}
if ($Case.Count -eq 2 -and $HostKind.Count -eq 2) {
    $mercatiaResults | Export-Csv -Encoding UTF8 -NoTypeInformation (Join-Path $Root 'results.csv')
}
$mercatiaResults | Format-Table
