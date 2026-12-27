# Installs the program silently, opens it, builds an album from generated pictures and uninstalls.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force check, pics | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$setup = (Get-ChildItem dist/*.exe)[0].FullName
$dir = "$env:LOCALAPPDATA\Programs\PixAlbum"; $exe = "$dir\PixAlbum.exe"
function Shot($name) { $b = [Windows.Forms.SystemInformation]::VirtualScreen; $m = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($b.X, $b.Y, 0, 0, $m.Size); $m.Save("$PWD\check\$name.png"); $g.Dispose(); $m.Dispose() }
# the wizard itself, for a look at the Hebrew pages
$w = Start-Process $setup -PassThru; Start-Sleep 6; Shot 'setup1'; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 2; Shot 'setup2'; [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 2; Shot 'setup3'; if (!$w.HasExited) { $w.Kill() }; Start-Sleep 1
$p = Start-Process $setup '/S' -PassThru -Wait; if ($p.ExitCode) { throw "setup exit code $($p.ExitCode)" }
if (!(Test-Path $exe)) { throw 'program missing' }
$n = (Get-ChildItem "$dir\assets\stickers" -Recurse -File).Count; "stickers: $n"; if ($n -lt 325) { throw 'stickers missing' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PixAlbum'; Get-ItemProperty $key | Format-List DisplayName, DisplayVersion, EstimatedSize
$lnk = Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs", ([Environment]::GetFolderPath('Desktop')) -Filter *.lnk | Where-Object { (New-Object -ComObject WScript.Shell).CreateShortcut($_.FullName).TargetPath -eq $exe }
"shortcuts: $($lnk.Count)"; if ($lnk.Count -lt 2) { Write-Warning 'fewer shortcuts than expected' }

$r = New-Object Random 7
foreach ($i in 1..14) { $m = New-Object Drawing.Bitmap 1200, 800; $g = [Drawing.Graphics]::FromImage($m); $g.Clear([Drawing.Color]::FromArgb($r.Next(90, 255), $r.Next(90, 255), $r.Next(90, 255)))
  foreach ($k in 1..160) { $c = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($r.Next(256), $r.Next(256), $r.Next(256))); $g.FillEllipse($c, $r.Next(1200), $r.Next(800), $r.Next(20, 260), $r.Next(20, 260)) }
  $m.Save("$PWD\pics\p$i.jpg", [Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $m.Dispose() }

$app = Start-Process $exe -PassThru; Start-Sleep 12; if ($app.HasExited) { throw "program closed by itself, code $($app.ExitCode)" }
$app.Refresh(); "window: $($app.MainWindowTitle), memory MB: $([int]($app.WorkingSet64 / 1MB))"; if ($app.MainWindowHandle -eq 0) { throw 'no window' }
Shot 'home'

# a silent reinstall must close the open program by itself
$p = Start-Process $setup '/S' -PassThru -Wait; if ($p.ExitCode) { throw "reinstall exit code $($p.ExitCode)" }
if (!$app.WaitForExit(5000)) { throw 'program did not close for the update' }

# the local AI engine with a small real model, in a folder with a Hebrew name
$md = "$PWD\" + [char]0x05DE + [char]0x05D5 + [char]0x05D3 + [char]0x05DC; New-Item -ItemType Directory -Force $md | Out-Null
Invoke-WebRequest 'https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main/SmolVLM-256M-Instruct-Q8_0.gguf' -OutFile "$md\m.gguf"
$p = Start-Process $exe @('--ask', "`"$md\m.gguf`"", '"What is the capital of France?"') -PassThru -RedirectStandardOutput check\ask.txt; if (!$p.WaitForExit(120000)) { $p.Kill(); Copy-Item "$env:APPDATA\PixAlbum\local-ai.log" check; throw 'local AI timed out' }
Get-Content check\ask.txt; Copy-Item "$env:APPDATA\PixAlbum\local-ai.log" check; if (!(Select-String -Quiet '^OK' check\ask.txt)) { throw 'local AI failed' }
Start-Sleep 1; if (Get-Process llama-server -ErrorAction SilentlyContinue) { throw 'local AI engine left running' }

$pdf = "$PWD\check\album.pdf"
$p = Start-Process $exe @('--auto', "`"$PWD\pics`"", "`"$pdf`"") -PassThru -RedirectStandardOutput check\auto.txt; if (!$p.WaitForExit(240000)) { $p.Kill(); throw 'album timed out' }
Get-Content check\auto.txt; if (!(Test-Path $pdf) -or (Get-Item $pdf).Length -lt 100KB) { throw 'album was not created' }; "pdf bytes: $((Get-Item $pdf).Length)"

Start-Process "$dir\Uninstall.exe" '/S' -Wait; foreach ($i in 1..30) { if (!(Test-Path $dir)) { break }; Start-Sleep 1 }
if ((Test-Path $exe) -or (Test-Path $key)) { throw 'uninstall left files behind' }
if (!(Test-Path "$env:APPDATA\PixAlbum")) { throw 'uninstall removed user data' }
'all checks passed'
