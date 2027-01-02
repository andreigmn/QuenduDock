# Refresh packaged PNG sizes from the approved, transparent master.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$source = [System.Drawing.Image]::FromFile("$PSScriptRoot/assets/shark.png")
try {
    foreach ($size in 16,20,24,32,40,48,64,128,256,512) {
        $path = if ($size -eq 512) { "$PSScriptRoot/desktop/icon.png" } else { "$PSScriptRoot/assets/badge$size.png" }
        $image = [System.Drawing.Bitmap]::new($size,$size)
        try {
            $graphics = [System.Drawing.Graphics]::FromImage($image)
            try {
                $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $graphics.DrawImage($source,0,0,$size,$size)
            } finally { $graphics.Dispose() }
            $image.Save($path,[System.Drawing.Imaging.ImageFormat]::Png)
        } finally { $image.Dispose() }
    }
} finally { $source.Dispose() }
