# Makes icon.png (256x256, also the logo in the window) and icon.ico from logo-source.png.
Add-Type -AssemblyName System.Drawing
$src = [Drawing.Bitmap]::FromFile("$PSScriptRoot\logo-source.png")
$crop = New-Object Drawing.Rectangle 0, 88, 334, 334   # square centred on the face
function New-Icon([int]$n) {
    $b = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $big = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($big)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
    $wrap = New-Object Drawing.Imaging.ImageAttributes; $wrap.SetWrapMode('TileFlipXY')
    $g.DrawImage($src, (New-Object Drawing.Rectangle 0, 0, $n, $n), $crop.X, $crop.Y, $crop.Width, $crop.Height, 'Pixel', $wrap); $g.Dispose()
    # rounded corners
    $d = [Math]::Max(2, $n * 0.36); $p = New-Object Drawing.Drawing2D.GraphicsPath
    $p.AddArc(0, 0, $d, $d, 180, 90); $p.AddArc($n - $d, 0, $d, $d, 270, 90)
    $p.AddArc($n - $d, $n - $d, $d, $d, 0, 90); $p.AddArc(0, $n - $d, $d, $d, 90, 90); $p.CloseFigure()
    $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.FillPath((New-Object Drawing.TextureBrush $big), $p); $g.Dispose()
    $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); , $m.ToArray()
}
$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$png = @{}; foreach ($n in $sizes) { $png[$n] = New-Icon $n }
[IO.File]::WriteAllBytes("$PSScriptRoot\icon.png", $png[256])
$w = New-Object IO.BinaryWriter ([IO.File]::Create("$PSScriptRoot\icon.ico"))
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$at = 6 + 16 * $sizes.Count
foreach ($n in $sizes) {
    $w.Write([byte]($n % 256)); $w.Write([byte]($n % 256)); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$png[$n].Length); $w.Write([uint32]$at); $at += $png[$n].Length
}
foreach ($n in $sizes) { $w.Write([byte[]]$png[$n]) }
$w.Close(); $src.Dispose()
