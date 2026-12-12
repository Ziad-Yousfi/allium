Add-Type -AssemblyName System.Drawing

$out = Join-Path $PSScriptRoot "..\desktop\Assets"
New-Item -ItemType Directory -Force -Path $out | Out-Null

function New-Logo([int]$size) {
  $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.Clear([System.Drawing.Color]::Transparent)

  $s = [double]$size
  # fond arrondi
  $pad = $s * 0.06
  $rect = New-Object System.Drawing.RectangleF($pad, $pad, ($s - 2 * $pad), ($s - 2 * $pad))
  $radius = $s * 0.22
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $radius * 2
  $path.AddArc($rect.X, $rect.Y, $d, $d, 180, 90)
  $path.AddArc(($rect.Right - $d), $rect.Y, $d, $d, 270, 90)
  $path.AddArc(($rect.Right - $d), ($rect.Bottom - $d), $d, $d, 0, 90)
  $path.AddArc($rect.X, ($rect.Bottom - $d), $d, $d, 90, 90)
  $path.CloseFigure()

  $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    $rect,
    [System.Drawing.Color]::FromArgb(255, 16, 21, 18),
    [System.Drawing.Color]::FromArgb(255, 9, 11, 13),
    45.0)
  $g.FillPath($brush, $path)

  $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(70, 110, 231, 164), [float]($s * 0.012))
  $g.DrawPath($pen, $path)

  # lueur
  $glow = New-Object System.Drawing.Drawing2D.GraphicsPath
  $glow.AddEllipse($s * 0.18, $s * 0.1, $s * 0.64, $s * 0.64)
  $glowBrush = New-Object System.Drawing.Drawing2D.PathGradientBrush($glow)
  $glowBrush.CenterColor = [System.Drawing.Color]::FromArgb(46, 110, 231, 164)
  $glowBrush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 110, 231, 164))
  $g.FillPath($glowBrush, $glow)

  # tige
  $stem = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 56, 217, 150), [float]($s * 0.045))
  $stem.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
  $stem.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
  $g.DrawLine($stem, [float]($s * 0.5), [float]($s * 0.78), [float]($s * 0.5), [float]($s * 0.47))

  # deux feuilles
  $leafBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
    (New-Object System.Drawing.RectangleF(0, 0, $s, $s)),
    [System.Drawing.Color]::FromArgb(255, 150, 245, 183),
    [System.Drawing.Color]::FromArgb(255, 48, 205, 140),
    60.0)

  $g.TranslateTransform([float]($s * 0.5), [float]($s * 0.5))
  $g.RotateTransform(-38)
  $g.FillEllipse($leafBrush, [float]($s * -0.34), [float]($s * -0.19), [float]($s * 0.34), [float]($s * 0.24))
  $g.ResetTransform()

  $g.TranslateTransform([float]($s * 0.5), [float]($s * 0.5))
  $g.RotateTransform(38)
  $leaf2 = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(210, 98, 232, 168))
  $g.FillEllipse($leaf2, [float]($s * 0.0), [float]($s * -0.19), [float]($s * 0.34), [float]($s * 0.24))
  $g.ResetTransform()

  $g.Dispose()
  return $bmp
}

function Save-Png([System.Drawing.Bitmap]$bmp, [string]$path) {
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
}

$png32 = New-Logo 32
Save-Png $png32 (Join-Path $out "32x32.png")
$png128 = New-Logo 128
Save-Png $png128 (Join-Path $out "128x128.png")
$png256 = New-Logo 256
Save-Png $png256 (Join-Path $out "128x128@2x.png")
Save-Png $png256 (Join-Path $out "allium.png")

# ICO multi-tailles (entrées PNG)
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$blobs = @()
foreach ($sz in $sizes) {
  $bmp = New-Logo $sz
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $blobs += ,@($sz, $ms.ToArray())
  $ms.Dispose()
  $bmp.Dispose()
}

$icoPath = Join-Path $out "allium.ico"
$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
foreach ($entry in $blobs) {
  $sz = $entry[0]
  $data = $entry[1]
  $dim = if ($sz -ge 256) { 0 } else { $sz }
  $bw.Write([Byte]$dim)
  $bw.Write([Byte]$dim)
  $bw.Write([Byte]0)
  $bw.Write([Byte]0)
  $bw.Write([UInt16]1)
  $bw.Write([UInt16]32)
  $bw.Write([UInt32]$data.Length)
  $bw.Write([UInt32]$offset)
  $offset += $data.Length
}
foreach ($entry in $blobs) {
  $bw.Write([Byte[]]$entry[1])
}
$bw.Flush()
$bw.Close()

$png32.Dispose(); $png128.Dispose(); $png256.Dispose()
Get-ChildItem $out | Select-Object Name, Length | Format-Table -AutoSize
