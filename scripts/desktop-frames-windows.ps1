# The picture rule on Windows, photographed from the binary on the release page.
#
# Same shape as scripts/desktop-frames-macos.sh: a real server, a picture seeded through it, and a session seeded with
# the client's own core (`koko-seed` with KOKO_SEED_DATA_DIR) so nothing is typed into a window. What differs is the
# capture: Windows has no `screencapture`, so this takes the screen with System.Drawing, which needs a desktop session -
# a windows-latest runner has one.
#
#   powershell -File scripts/desktop-frames-windows.ps1 -Client <koko-client-windows.exe> -Tag v4.3.67
param(
  [Parameter(Mandatory = $true)][string]$Client,
  [Parameter(Mandatory = $true)][string]$Tag,
  [int]$ExpectPx = 240,
  [double]$Scale = 1
)
$ErrorActionPreference = 'Stop'

$D = Join-Path $env:RUNNER_TEMP "winframe"
Remove-Item -Recurse -Force $D -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $D, "$D\files", "$D\app" | Out-Null
$port = 8173

Write-Host "client: $Client"
if (-not (Test-Path $Client)) { throw "no client at $Client" }

$env:KOKO_FILES = "$D\files"
$env:KOKO_DB = "$D\sim.db"
$env:KOKO_BIND = "127.0.0.1:$port"
$srv = Start-Process -FilePath ".\target\release\koko-server.exe" -PassThru `
  -RedirectStandardOutput "$D\server.log" -RedirectStandardError "$D\server.err"
$ready = $false
for ($i = 0; $i -lt 60; $i++) {
  try { $c = New-Object Net.Sockets.TcpClient("127.0.0.1", $port); $c.Close(); $ready = $true; break } catch { Start-Sleep -Milliseconds 500 }
}
if (-not $ready) { Get-Content "$D\server.err" -ErrorAction SilentlyContinue; throw "the server never listened on $port" }

# The picture: the same 400x1200 saturated fixture the macOS and Linux runs use, so the band is measurable.
$env:FIXTURE = (Resolve-Path "scripts/fixtures/picture-400x1200.png").Path
node scripts/picseed.mjs "http://127.0.0.1:$port" 2>&1 | Tee-Object -FilePath "$D\seed.log"
if ($LASTEXITCODE -ne 0) { throw "seeding the picture failed" }

# The way in: sign in with the client's own core, persisting the token into the data dir the GUI will read.
$env:KOKO_SEED_DATA_DIR = "$D\app"
& ".\target\debug\seed.exe" "http://127.0.0.1:$port" alice password123 general "hello from windows" 2>&1 | Tee-Object -FilePath "$D\seed2.log"
if (-not (Test-Path "$D\app\koko-cache.db")) { throw "the seeding sign-in wrote no cache, so the client has no session to restore" }
Write-Host "signed in: $((Get-ChildItem "$D\app").Name -join ' ')"

$env:KOKO_DATA_DIR = "$D\app"
$env:KOKO_FRAME_LOG = "1"
$app = Start-Process -FilePath $Client -PassThru -RedirectStandardOutput "$D\client.log" -RedirectStandardError "$D\client.err"

$drawn = $false
for ($i = 0; $i -lt 60; $i++) {
  Start-Sleep -Seconds 1
  if (Select-String -Path "$D\client.log", "$D\client.err" -Pattern "picture: id=" -Quiet -ErrorAction SilentlyContinue) { $drawn = $true; break }
  if ($app.HasExited) { break }
}
Write-Host "--- the app's own arithmetic"
Get-Content "$D\client.log", "$D\client.err" -ErrorAction SilentlyContinue | Select-String -Pattern "picture: id=|draw_image" | Select-Object -Last 4
if (-not $drawn) {
  Get-Content "$D\client.log", "$D\client.err" -ErrorAction SilentlyContinue | Select-Object -Last 40
  throw "the client never logged a drawn picture, so a frame here would show whatever was on screen"
}

Start-Sleep -Seconds 4
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object System.Drawing.Bitmap $vs.Width, $vs.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($vs.Left, $vs.Top, 0, 0, $bmp.Size)
$shot = Join-Path (Get-Location) "desktop-picture-$Tag-windows.png"
$bmp.Save($shot, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Host "frame: $shot ($($vs.Width)x$($vs.Height))"

$fail = 0
$line = (Get-Content "$D\client.log", "$D\client.err" -ErrorAction SilentlyContinue | Select-String -Pattern "picture: id=\S+ drawn_h=[0-9.]+ cap=[0-9.]+ column=[0-9.]+" | Select-Object -Last 1).Matches.Value
Write-Host "client line: $line"
if ($line -match "drawn_h=240\.0 cap=240\.0") { Write-Host "the client says it drew the picture at the 240 point cap" } else { Write-Host "::error::the client's own line does not say drawn_h=240.0 cap=240.0 (got: $line)"; $fail = 1 }

python scripts/check-picture-band.py $shot --expect-px $ExpectPx --scale $Scale
if ($LASTEXITCODE -ne 0) { $fail = 1 }

if ($fail -ne 0) { throw "the Windows frame does not show the picture at the cap" }
Write-Host "desktop frame on Windows: the released binary drew the picture at the cap, and the frame measures it"
