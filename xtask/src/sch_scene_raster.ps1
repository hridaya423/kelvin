param([string]$Mode, [string]$In, [double]$W, [double]$H, [int]$Px, [int]$Py, [string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.IO;
public static class Raster {
  public static void ToPbm(string png, string pbm) {
    using (var bmp = new Bitmap(png)) {
      int w = bmp.Width, h = bmp.Height;
      var data = bmp.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadOnly, PixelFormat.Format24bppRgb);
      int stride = data.Stride; byte[] buf = new byte[stride * h];
      System.Runtime.InteropServices.Marshal.Copy(data.Scan0, buf, 0, buf.Length); bmp.UnlockBits(data);
      int rb = (w + 7) / 8; byte[] o = new byte[rb * h];
      for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        int i = y * stride + x * 3; int lum = (buf[i] + buf[i + 1] + buf[i + 2]) / 3;
        if (lum < 128) o[y * rb + (x >> 3)] |= (byte)(0x80 >> (x & 7));
      }
      using (var fs = File.Create(pbm)) { var hdr = System.Text.Encoding.ASCII.GetBytes("P4\n" + w + " " + h + "\n"); fs.Write(hdr, 0, hdr.Length); fs.Write(o, 0, o.Length); }
    }
  }
  public static void BmpToPng(string bmp, string png) {
    using (var image = new Bitmap(bmp)) { image.Save(png, ImageFormat.Png); }
  }
}
'@
if ($Mode -eq 'png') {
  [Raster]::BmpToPng($In, $Out)
  exit 0
}
$culture = [cultureinfo]::InvariantCulture
$src = [System.IO.File]::ReadAllText($In)
$viewBox = '0 0 {0} {1}' -f $W.ToString($culture), $H.ToString($culture)
$dst = [regex]::Replace($src, 'width="[^"]*mm"\s+height="[^"]*mm"\s+viewBox="[^"]*"', "width=`"$Px`" height=`"$Py`" viewBox=`"$viewBox`" preserveAspectRatio=`"none`"", 1)
$svg = "$Out.svg"
[System.IO.File]::WriteAllText($svg, $dst)
$png = "$Out.png"
if (Test-Path $png) { Remove-Item $png }
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$userData = 'D:\kelvin\tmp\edge-sch-scene'
$arguments = @('--headless=new', '--disable-gpu', '--no-first-run', "--user-data-dir=$userData", "--screenshot=$png", "--window-size=$Px,$Py", '--force-device-scale-factor=1', '--hide-scrollbars', '--default-background-color=FFFFFFFF', ('file:///' + $svg.Replace('\', '/')))
$proc = Start-Process -FilePath $edge -ArgumentList $arguments -PassThru -WindowStyle Hidden
try {
  if (-not $proc.WaitForExit(180000)) { $proc.Kill(); throw 'edge timed out' }
} finally {
  Start-Sleep -Milliseconds 500
  Remove-Item -Recurse -Force $userData -ErrorAction SilentlyContinue
}
if (-not (Test-Path $png)) { throw 'no screenshot' }
[Raster]::ToPbm($png, $Out)
