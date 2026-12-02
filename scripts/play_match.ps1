# Screen matcher for lift scenarios (play_screens.py starts it). W-BATTLE2's metric, unchanged, so
# the scenario limits measured with it still hold.
# First line in: the scenario's match table as JSON:
#   {"screens": {name: reference}, "parts": {name: {"region": [l, t, w, h], "refs": [reference]}},
#    "colours": {name: [l, t, w, h]}}
# References are captures of the whole player window; regions are fractions of the 16:9 picture.
# It answers "ready", then for each line "frame <png>" (a pipe capture: the presented 1920 x 1080
# frame) or "window <png>" (a whole-window capture) one line of name=value: each screen's
# distance, each part's distance to its nearest reference, each colour (blue less red, at least
# 0) and the picture's mean. A distance is the mean difference of 64 x 36 cells of R, G, B, 0 to
# 255. An unreadable picture answers "error=<why>". Reads only.
$ErrorActionPreference = 'Stop'
[System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = 'BelowNormal'
Add-Type -AssemblyName System.Drawing

function Average($bitmap, $from) {
    $small = [System.Drawing.Bitmap]::new(64, 36); $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
    $g.DrawImage($bitmap, [System.Drawing.RectangleF]::new(0, 0, 64, 36), $from,
        [System.Drawing.GraphicsUnit]::Pixel); $g.Dispose()
    $values = [int[]]::new(64 * 36 * 3); $i = 0
    foreach ($y in 0..35) { foreach ($x in 0..63) {
        $p = $small.GetPixel($x, $y); $values[$i++] = $p.R; $values[$i++] = $p.G; $values[$i++] = $p.B } }
    $small.Dispose(); return , $values
}

# The picture inside a capture: a window has an 18 px frame at the left, right and bottom and 85 px
# at the top, and the player centres the 16:9 picture; a pipe capture is the frame alone.
function Picture($bitmap, $kind) {
    if ($kind -eq 'window') {
        $cw = $bitmap.Width - 36; $ch = $bitmap.Height - 103; $vw = [math]::Min($cw, $ch * 16 / 9)
        $vh = $vw * 9 / 16; return @((18 + ($cw - $vw) / 2), (85 + ($ch - $vh) / 2), $vw, $vh)
    }
    if ($bitmap.Width -ne 1920 -or $bitmap.Height -ne 1080) {
        throw "not a presented frame: $($bitmap.Width) x $($bitmap.Height)"
    }
    return @(0, 0, 1920, 1080)
}

function Part($path, $kind, $region) {
    $bitmap = [System.Drawing.Bitmap]::new($path)
    try {
        $x, $y, $w, $h = Picture $bitmap $kind
        if ($null -eq $region) { $region = @(0, 0, 1, 1) }
        $from = [System.Drawing.RectangleF]::new($x + $region[0] * $w, $y + $region[1] * $h,
            $region[2] * $w, $region[3] * $h)
        return , (Average $bitmap $from)
    } finally { $bitmap.Dispose() }
}

function Distance($a, $b) {
    $sum = 0; for ($i = 0; $i -lt $a.Length; $i++) { $sum += [math]::Abs($a[$i] - $b[$i]) }
    [math]::Round($sum / $a.Length, 2)
}

$config = [Console]::In.ReadLine() | ConvertFrom-Json
$screens = [ordered]@{}
foreach ($s in $config.screens.PSObject.Properties) { $screens[$s.Name] = Part $s.Value window $null }
$parts = [ordered]@{}
foreach ($p in $config.parts.PSObject.Properties) {
    # a list, so that one reference stays one array of cells instead of being unrolled
    $refs = [System.Collections.Generic.List[object]]::new()
    foreach ($r in @($p.Value.refs)) { $refs.Add((Part $r window $p.Value.region)) }
    $parts[$p.Name] = @{ region = $p.Value.region; refs = $refs }
}
[Console]::Out.WriteLine('ready')
while ($null -ne ($line = [Console]::In.ReadLine())) {
    try {
        $kind, $path = $line -split ' ', 2
        $whole = Part $path $kind $null; $out = @()
        foreach ($name in $screens.Keys) { $out += "$name=$(Distance $whole $screens[$name])" }
        foreach ($name in $parts.Keys) {
            $mine = Part $path $kind $parts[$name].region
            $near = [double]::MaxValue
            foreach ($r in $parts[$name].refs) { $near = [math]::Min($near, (Distance $mine $r)) }
            $out += "$name=$near"
        }
        foreach ($c in $config.colours.PSObject.Properties) {
            $mine = Part $path $kind $c.Value; $sum = 0
            for ($i = 0; $i -lt $mine.Length; $i += 3) { $sum += $mine[$i + 2] - $mine[$i] }
            $out += "$($c.Name)=$([math]::Round([math]::Max(0, $sum / ($mine.Length / 3)), 2))"
        }
        $total = 0; foreach ($v in $whole) { $total += $v }
        $out += "mean=$([math]::Round($total / $whole.Length, 2))"
        [Console]::Out.WriteLine($out -join ' ')
    } catch { [Console]::Out.WriteLine("error=$($_.Exception.Message -replace '\s+', ' ')") }
}
