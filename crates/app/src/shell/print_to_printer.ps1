$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
Add-Type -AssemblyName System.Drawing
$null = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$null = [Windows.Data.Pdf.PdfDocument, Windows.Data.Pdf, ContentType = WindowsRuntime]
$null = [Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType = WindowsRuntime]
$extensions = [System.WindowsRuntimeSystemExtensions]
$ofResult = $extensions.GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
function Await($operation, $type) {
    $task = $ofResult.MakeGenericMethod($type).Invoke($null, @($operation))
    try { $task.Wait(-1) | Out-Null } catch { throw $_.Exception.InnerException }
    $task.Result
}
function AwaitAction($action) {
    $task = $extensions.GetMethod('AsTask', [Type[]]@([Windows.Foundation.IAsyncAction])).Invoke($null, @($action))
    try { $task.Wait(-1) | Out-Null } catch { throw $_.Exception.InnerException }
}
$printer = $env:KELVIN_PRINTER
$output = $env:KELVIN_PRINT_OUTPUT
$settings = New-Object System.Drawing.Printing.PrinterSettings
if ($printer) {
    $settings.PrinterName = $printer
    if (-not $settings.IsValid) { throw "the printer $printer does not exist" }
}
if ($output) {
    $settings.PrintToFile = $true
    $settings.PrintFileName = $output
}
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:KELVIN_PRINT_FILE)) ([Windows.Storage.StorageFile])
$document = Await ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
$pages = @()
for ($index = 0; $index -lt $document.PageCount; $index++) {
    $page = $document.GetPage($index)
    $options = New-Object Windows.Data.Pdf.PdfPageRenderOptions
    $options.DestinationWidth = [uint32]($page.Size.Width * 300 / 72)
    $options.DestinationHeight = [uint32]($page.Size.Height * 300 / 72)
    $stream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
    AwaitAction ($page.RenderToStreamAsync($stream, $options))
    $source = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($stream.GetInputStreamAt(0))
    $copy = New-Object System.IO.MemoryStream
    $source.CopyTo($copy)
    $pages += [System.Drawing.Image]::FromStream($copy)
}
$script:pages = $pages
$script:next = 0
$print = New-Object System.Drawing.Printing.PrintDocument
$print.PrinterSettings = $settings
$print.DocumentName = 'Kelvin print'
$print.PrintController = New-Object System.Drawing.Printing.StandardPrintController
$print.add_QueryPageSettings({
    param($sender, $e)
    $picture = $script:pages[$script:next]
    $e.PageSettings.Landscape = $picture.Width -gt $picture.Height
})
$print.add_PrintPage({
    param($sender, $e)
    $picture = $script:pages[$script:next]
    $area = $e.PageBounds
    $factor = [Math]::Min($area.Width / $picture.Width, $area.Height / $picture.Height)
    $width = [int]($picture.Width * $factor)
    $height = [int]($picture.Height * $factor)
    $e.Graphics.DrawImage($picture, $area.X + [int](($area.Width - $width) / 2), $area.Y + [int](($area.Height - $height) / 2), $width, $height)
    $script:next++
    $e.HasMorePages = $script:next -lt $script:pages.Count
})
$print.Print()
