param([string]$Source = (Join-Path (Split-Path $PSScriptRoot) 'assets\logo-original.png'))
# The supplied image is preserved verbatim. Only ICO renditions are resized.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assets = Join-Path (Split-Path $PSScriptRoot) 'assets'
$original = [System.Drawing.Image]::FromFile($Source)
$sizes = @(16,20,24,32,40,48,64,128,256)
$entries = @()
try {
    foreach ($size in $sizes) {
        $small = New-Object System.Drawing.Bitmap($size,$size)
        $g = [System.Drawing.Graphics]::FromImage($small)
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.InterpolationMode = 'HighQualityBicubic'
        $g.PixelOffsetMode = 'HighQuality'
        $scale = [Math]::Min($size / $original.Width, $size / $original.Height)
        $w = [int][Math]::Round($original.Width * $scale)
        $h = [int][Math]::Round($original.Height * $scale)
        $g.DrawImage($original, [int](($size-$w)/2), [int](($size-$h)/2), $w, $h)
        $memory = New-Object System.IO.MemoryStream
        $small.Save($memory,[System.Drawing.Imaging.ImageFormat]::Png)
        $entries += ,@{ Size=$size; Bytes=$memory.ToArray() }
        $g.Dispose(); $small.Dispose(); $memory.Dispose()
    }
    $file = [System.IO.File]::Create((Join-Path $assets 'app.ico'))
    $writer = New-Object System.IO.BinaryWriter($file)
    try {
        $writer.Write([UInt16]0); $writer.Write([UInt16]1); $writer.Write([UInt16]$entries.Count)
        $offset = 6 + 16*$entries.Count
        foreach ($entry in $entries) {
            $dimension = if ($entry.Size -eq 256) { 0 } else { $entry.Size }
            $writer.Write([byte]$dimension); $writer.Write([byte]$dimension)
            $writer.Write([byte]0); $writer.Write([byte]0)
            $writer.Write([UInt16]1); $writer.Write([UInt16]32)
            $writer.Write([UInt32]$entry.Bytes.Length); $writer.Write([UInt32]$offset)
            $offset += $entry.Bytes.Length
        }
        foreach ($entry in $entries) { $writer.Write([byte[]]$entry.Bytes) }
    } finally { $writer.Dispose(); $file.Dispose() }
} finally { $original.Dispose() }
