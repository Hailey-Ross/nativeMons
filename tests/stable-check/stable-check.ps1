<#
Decides whether a release package is fit to be the stable build. Run before moving main.

  stable-check.ps1 -Package <zip> -Work <empty folder> -RomFolder <folder> -Report <folder> [options]
  stable-check.ps1 -Report <folder> -Retest | -Groups saves,sync | -Skip play | -List

Groups, options and what each checks: notes/stable-check.md. Exit code 0 when every group passed.
#>
param(
  [string]$Package, [string]$Work, [string]$RomFolder,
  [string]$SaveFolder, [string]$ArtFolder, [string]$LauncherOverride, [string]$Report,
  [Alias('Stages')][string[]]$Groups,
  [string[]]$Skip = @(),
  [switch]$Retest, [switch]$List, [switch]$Keep, [switch]$Full, [int]$Jobs = 2,
  [ValidateSet('Idle','BelowNormal','Normal')][string]$Priority = 'Idle',   # what the launchers and games it starts run at
  [string[]]$Only = @(),   # play only these games (ids), on every engine they have
  [string[]]$Engines = @(),   # play only on these engines (gen1, fulldex, nativeplat, eidos, port, recomp, azahar, azaharplus, pc)
  # Optional extras the package doesn't carry, copied in (originals only read): an emulators folder (azahar, azaharplus),
  # a games folder (infinitefusion...), built 3DS libraries (a state\3ds\recomp folder), 3DS saves (<game>.main) and
  # PC game saves (<game>\*.rxdata).
  [string]$EmulatorFolder, [string]$PcGameFolder, [string]$RecompFolder, [string]$CtrSaveFolder, [string]$PcSaveFolder
)
$ErrorActionPreference = 'Continue'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$AllGroups = @('repo','package','scan','snapshots','saves','play','sync','window','updater','recomp')
if (-not $Report) { $Report = Join-Path $env:TEMP 'nativemons-stable-check' }
New-Item -ItemType Directory -Force $Report, "$Report\shots" | Out-Null
$Report = (Resolve-Path $Report).Path
function GroupFile([string]$g) { Join-Path $Report "group-$g.txt" }
function GroupState([string]$g) {
  $f = GroupFile $g
  if (-not (Test-Path $f)) { return 'NOT RUN' }
  $lines = @(Get-Content $f)
  if (@($lines | Where-Object { $_ -like "FAIL`t*" }).Count) { return 'FAILED' }
  return 'passed'
}
function Overview { foreach ($g in $AllGroups + 'suite' + 'integrity') { if (($g -in 'suite','integrity') -and -not (Test-Path (GroupFile $g))) { continue }; $n = if (Test-Path (GroupFile $g)) { @(Get-Content (GroupFile $g)).Count } else { 0 }; '{0,-10} {1,-8} {2} checks' -f $g, (GroupState $g), $n } }
if ($List) { Overview; exit 0 }
# (powershell -File passes "a,b" as one string.)
$Groups = @($Groups | ForEach-Object { $_ -split ',' } | Where-Object { $_ }); $Skip = @($Skip | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$bad = @(@($Groups) + @($Skip) | Where-Object { $_ -and $AllGroups -notcontains $_ })
if ($bad) { throw "Unknown group: $($bad -join ', '). Groups: $($AllGroups -join ' ')" }
if ($Retest) {
  $Groups = @($AllGroups | Where-Object { (GroupState $_) -ne 'passed' })
  if ((Test-Path (GroupFile 'suite')) -and (GroupState 'suite') -eq 'FAILED' -and -not $Groups) { $Groups = $AllGroups }
  if (-not $Groups) { 'Nothing failed or left to run.'; Overview; exit 0 }
  "Retesting: $($Groups -join ' ')"
}
if (-not $Groups) { $Groups = $AllGroups }
$Stages = @($Groups)
# Settings from the last run, unless given again.
$remember = Join-Path $Report 'last-run.json'
$was = if (Test-Path $remember) { Get-Content $remember -Raw | ConvertFrom-Json } else { $null }
foreach ($k in 'Package','Work','RomFolder','SaveFolder','ArtFolder','LauncherOverride','EmulatorFolder','PcGameFolder','RecompFolder','CtrSaveFolder','PcSaveFolder') {
  if (-not $PSBoundParameters.ContainsKey($k) -and -not (Get-Variable $k -ValueOnly) -and $was -and $was.$k) { Set-Variable $k $was.$k }
}
foreach ($k in 'Package','Work','RomFolder') { if (-not (Get-Variable $k -ValueOnly)) { throw "-$k is needed the first time." } }
@{ Package = $Package; Work = $Work; RomFolder = $RomFolder; SaveFolder = $SaveFolder; ArtFolder = $ArtFolder; LauncherOverride = $LauncherOverride; EmulatorFolder = $EmulatorFolder; PcGameFolder = $PcGameFolder; RecompFolder = $RecompFolder; CtrSaveFolder = $CtrSaveFolder; PcSaveFolder = $PcSaveFolder } | ConvertTo-Json | Set-Content $remember
if (Test-Path $Work) { if (Get-ChildItem $Work -Force | Select-Object -First 1) { throw "Work folder isn't empty: $Work" } }
New-Item -ItemType Directory -Force $Work | Out-Null
$Work = (Resolve-Path $Work).Path
# A group's old result goes when it runs again; the others stay.
foreach ($g in @($Stages | Where-Object { $Skip -notcontains $_ }) + 'suite' + 'integrity') { Remove-Item (GroupFile $g), "$(GroupFile $g).quick" -ErrorAction SilentlyContinue; if (-not $Full) { Set-Content "$(GroupFile $g).quick" '' } }
$app = Join-Path $Work 'app'; $exe = Join-Path $app 'NativeMonsLauncher.exe'; $st = Join-Path $Work 'state'
$results = New-Object System.Collections.ArrayList
$log = Join-Path $Report 'results.txt'
$header = "stable-check $(Get-Date -Format s)  package: $(Split-Path $Package -Leaf)$(if ($LauncherOverride) { '  LAUNCHER OVERRIDDEN' })"

function T([string]$stage, [string]$name, $ok, [string]$detail = '') {
  # (Only a string can be a skip: $true -eq 'skip' is true in PowerShell.)
  $state = if ($ok -is [string] -and $ok -eq 'skip') { 'SKIP' } elseif ($ok) { 'PASS' } else { 'FAIL' }
  [void]$results.Add([pscustomobject]@{ Stage = $stage; Name = $name; State = $state; Detail = $detail })
  $line = '{0,-4} {1,-10} {2}{3}' -f $state, $stage, $name, $(if ($detail) { "  [$detail]" })
  Write-Output $line
  Add-Content (GroupFile $stage) "$state`t$name`t$detail"
  $script:lastGroup = $stage
}
function On([string]$s) { ($Stages -contains $s) -and ($Skip -notcontains $s) }
. (Join-Path $PSScriptRoot 'events.ps1')
# A game makes its save file on first start, all FF until the player saves. That's empty, not damaged.
function IsBlank([string]$f) { foreach ($b in [IO.File]::ReadAllBytes($f)) { if ($b -ne 255 -and $b -ne 0) { return $false } }; return $true }
function Sha([string]$f) { (Get-FileHash -LiteralPath $f -Algorithm SHA1).Hash }
# The launcher is a windowed program: it's waited for, with a limit.
function Launcher([string[]]$a, [int]$seconds = 120) {
  $line = ($a | ForEach-Object { if ($_ -match '[\s]') { '"' + $_ + '"' } else { $_ } }) -join ' '
  $p = Start-Process $exe -ArgumentList $line -PassThru -WindowStyle Hidden
  try { $p.PriorityClass = $Priority } catch { }
  if (-not $p.WaitForExit($seconds * 1000)) { try { $p.Kill() } catch { }; return -999 }
  return $p.ExitCode
}
# A launcher with its own state and LOVE folders, so several can run side by side.
function Spawn([string]$argline, [string]$dir) {
  New-Item -ItemType Directory -Force "$dir\appdata" | Out-Null
  if (-not (Test-Path "$dir\state")) { Copy-Item $st "$dir\state" -Recurse }
  $psi = New-Object Diagnostics.ProcessStartInfo $exe, $argline; $psi.UseShellExecute = $false
  $psi.EnvironmentVariables['NATIVEMONS_STATE'] = "$dir\state"; $psi.EnvironmentVariables['APPDATA'] = "$dir\appdata"
  # No sound at all, whatever an engine does with its volume (SDL, and LOVE's OpenAL): the volume checks are separate.
  foreach ($k in 'SDL_AUDIODRIVER','SDL_AUDIO_DRIVER') { $psi.EnvironmentVariables[$k] = 'dummy' }; $psi.EnvironmentVariables['ALSOFT_DRIVERS'] = 'null'
  $psi.EnvironmentVariables['NATIVEMONS_TEST_PARALLEL'] = '1'
  $psi.EnvironmentVariables['NATIVEMONS_TEST_LOG'] = "$dir\test.log"
  # A console launcher (the Rust one) must not open a console window over the user's screen.
  $psi.CreateNoWindow = $true
  # Test windows on the test monitor (the user's monitor 3), not over what the user is doing.
  if ($script:testArea) { $psi.EnvironmentVariables['NATIVEMONS_TEST_SCREEN'] = $script:testScreen }
  $sp = [Diagnostics.Process]::Start($psi)
  try { $sp.PriorityClass = $Priority } catch { }
  $sp
}
# The launcher raises its games and Gen1Recomp's preparing to BelowNormal; the check keeps all of them at -Priority.
function Lower([int[]]$ids) { foreach ($i in $ids) { try { $q = Get-Process -Id $i -ErrorAction Stop; if ($q.PriorityClass -ne $Priority) { $q.PriorityClass = $Priority } } catch { } } }
Add-Type -AssemblyName System.Windows.Forms
$script:testScreen = 'DISPLAY3'
$script:testArea = @([Windows.Forms.Screen]::AllScreens | Where-Object { $_.DeviceName -like "*$script:testScreen" }) | ForEach-Object { $_.WorkingArea } | Select-Object -First 1
# A windowed launcher started with no console window (the Rust launcher is a console program).
function NoConsole([string]$argline) { $psi = New-Object Diagnostics.ProcessStartInfo $exe, $argline; $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; [Diagnostics.Process]::Start($psi) }
# Every launcher started from here, by any route, opens on the test monitor.
if ($script:testArea) { $env:NATIVEMONS_TEST_SCREEN = $script:testScreen }
# No launcher here captures title screens or towns in the background: no group tests that, and it plays games out of
# sight (which "nothing was started by accident" can't tell from a stray start) and loads the PC.
$env:NATIVEMONS_TEST_NO_CAPTURE = '1'
# Discord presence goes to a file, never to the user's Discord.
$env:NATIVEMONS_TEST_DISCORD = Join-Path $Report 'discord-frames.txt'
# Any window of these processes still on another monitor goes to the test monitor's left or right half.
$script:movedWins = @{}
function ToTestScreen([int[]]$ids, [int]$half) {
  if (-not $script:testArea) { return }
  foreach ($w in @([StableWin]::Windows($ids))) {
    $key = [string]$w.MainWindowHandle
    if ($script:movedWins.ContainsKey($key)) { continue }
    $script:movedWins[$key] = 1
    # One already there stays where it opened (Zakuro opens on the launcher's screen; moved, a wide one hangs off it).
    $r = New-Object StableWin+RECT; [void][StableWin]::GetWindowRect($w.MainWindowHandle, [ref]$r)
    if ($r.L -ge $script:testArea.X -and $r.L -lt $script:testArea.X + $script:testArea.Width) { continue }
    [StableWin]::MoveTo($w.MainWindowHandle, $script:testArea.X + 40 + ($half % 2) * [int]($script:testArea.Width / 2), $script:testArea.Y + 40)
  }
}
function Bridge { $b = Join-Path $app 'tools\mon-bridge\mon-bridge.exe'; $o = & $b @args 2>&1; [pscustomobject]@{ Code = $LASTEXITCODE; Out = ($o | ForEach-Object { "$_" }) } }
# Everything run from the test's app folder but the launcher: gbawide, node and anything new count too.
function GameProcs {
  foreach ($p in (Get-Process -ErrorAction SilentlyContinue)) { try { if ($p.ProcessName -ne 'NativeMonsLauncher' -and $p.Path -and $p.Path.StartsWith($app, [StringComparison]::OrdinalIgnoreCase)) { $p } } catch { } }
}
function ClearGames { foreach ($p in @(GameProcs)) { try { $p.Kill() } catch { } }; Start-Sleep 1 }
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class StableWin {
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool RedrawWindow(IntPtr h, IntPtr r, IntPtr g, uint f);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  public struct RECT { public int L, T, R, B; }
  public struct POINT { public int X, Y; }
  public static string ScreenShot(IntPtr h, string f) { RECT r; if (!GetClientRect(h, out r) || r.R < 1 || r.B < 1) return ""; var o = new POINT(); ClientToScreen(h, ref o); using (var b = new Bitmap(r.R, r.B)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(o.X, o.Y, 0, 0, new Size(r.R, r.B)); b.Save(f); } return r.R + "x" + r.B; }
  public static string Shot(IntPtr h, string f) { RECT r; if (!GetClientRect(h, out r) || r.R < 1 || r.B < 1) return ""; using (var b = new Bitmap(r.R, r.B)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 3); g.ReleaseHdc(dc); } b.Save(f); } return r.R + "x" + r.B; }
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
  // Moves a window to (x, y) without resizing, raising or focusing it.
  public static void MoveTo(IntPtr h, int x, int y) { SetWindowPos(h, IntPtr.Zero, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010); }
  public static void Key(IntPtr h, int k) { PostMessage(h, 0x100, (IntPtr)k, IntPtr.Zero); PostMessage(h, 0x101, (IntPtr)k, IntPtr.Zero); System.Threading.Thread.Sleep(350); }
  // How many colours in a sample of the picture: a blank or failed drawing has one.
  public static int Colours(string f) { return Colours(f, 0); }
  // The same, leaving out a margin of the picture (an emulator's menu and status bars).
  public static int Colours(string f, int marginPercent) { using (var b = new Bitmap(f)) { var seen = new System.Collections.Generic.HashSet<int>(); int my = b.Height * marginPercent / 100, mx = b.Width * marginPercent / 100; for (int y = my; y < b.Height - my; y += Math.Max(1, b.Height / 40)) for (int x = mx; x < b.Width - mx; x += Math.Max(1, b.Width / 40)) seen.Add(b.GetPixel(x, y).ToArgb()); return seen.Count; } }
  // A process's visible, titled windows: .NET's MainWindowHandle can pick an untitled helper window instead.
  public delegate bool EnumCb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumCb cb, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, EnumCb cb, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  // A window's size and the text of its controls (what a message box says).
  public static string Describe(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var t = new System.Collections.Generic.List<string>();
    EnumChildWindows(h, (c, l) => { var s = new System.Text.StringBuilder(512); GetWindowText(c, s, 512); if (s.Length > 0) t.Add(s.ToString().Replace("\r", " ").Replace("\n", " ")); return true; }, IntPtr.Zero);
    return (r.R - r.L) + "x" + (r.B - r.T) + (t.Count > 0 ? ": " + string.Join(" / ", t.ToArray()) : "");
  }
  public class Win { public int Id; public IntPtr MainWindowHandle; public string MainWindowTitle; public bool CloseMainWindow() { return PostMessage(MainWindowHandle, 0x10, IntPtr.Zero, IntPtr.Zero); } }
  public static Win[] Windows(int[] ids) {
    var r = new System.Collections.Generic.List<Win>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (Array.IndexOf(ids, (int)p) < 0 || !IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero) return true;
      // Background jobs (Gen1Recomp's imports, picture captures) open far off-screen and hide: never a game window.
      RECT wr; if (GetWindowRect(h, out wr) && wr.L <= -20000) return true;
      var s = new System.Text.StringBuilder(512); GetWindowText(h, s, 512); if (s.Length > 0) r.Add(new Win { Id = (int)p, MainWindowHandle = h, MainWindowTitle = s.ToString() }); return true; }, IntPtr.Zero);
    return r.ToArray();
  }
}
'@
function RomList { Get-ChildItem -LiteralPath $RomFolder -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -match '^\.(gb|gbc|gba|nds|3ds|cci)$' } | ForEach-Object { "$($_.FullName)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" } | Sort-Object }

$script:played = @(); $oldAppData = $env:APPDATA; $romsBefore = RomList; $saveHashes = @{}
if ($SaveFolder) { Get-ChildItem -LiteralPath $SaveFolder -Filter *.sav -File | ForEach-Object { $saveHashes[$_.FullName] = Sha $_.FullName } }
if ($CtrSaveFolder) { Get-ChildItem -LiteralPath $CtrSaveFolder -Filter *.main -File | ForEach-Object { $saveHashes[$_.FullName] = Sha $_.FullName } }
if ($PcSaveFolder) { Get-ChildItem -LiteralPath $PcSaveFolder -Filter *.rxdata -File -Recurse | ForEach-Object { $saveHashes[$_.FullName] = Sha $_.FullName } }
# The keeper, for the whole run and every group: whatever runs from the test folder is held at -Priority (Idle by default; the launcher raises
# its games), and its windows go to the test monitor, so the PC stays usable.
$area = $script:testArea
$keeper = Start-Job -ArgumentList $Work, $(if ($area) { @($area.X, $area.Y, $area.Width) } else { @(-1, 0, 0) }), $Priority -ScriptBlock {
  param($root, $box, $prio)
  Add-Type @'
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Keep {
  delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cb cb, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  struct R { public int L, T, Rt, B; }
  public static void Move(int[] ids, int ax, int ay, int aw) {
    var n = 0;
    EnumWindows((h, l) => { uint p; R r; GetWindowThreadProcessId(h, out p);
      if (Array.IndexOf(ids, (int)p) >= 0 && IsWindowVisible(h) && GetWindowRect(h, out r) && r.Rt - r.L > 100 && r.L > -10000 && (r.L < ax || r.L >= ax + aw))
        SetWindowPos(h, IntPtr.Zero, ax + 40 + (n++ % 2) * (aw / 2), ay + 40, 0, 0, 0x0001 | 0x0004 | 0x0010);
      return true; }, IntPtr.Zero);
  }
}
'@
  while ($true) {
    $mine = @(Get-Process | Where-Object { try { $_.Path -and $_.Path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) } catch { $false } })
    foreach ($p in $mine) { try { if ($p.PriorityClass -ne $prio) { $p.PriorityClass = $prio } } catch { } }
    if ($box[0] -ge 0 -and $mine.Count) { [Keep]::Move([int[]]@($mine | ForEach-Object { $_.Id }), $box[0], $box[1], $box[2]) }
    Start-Sleep -Milliseconds 700
  }
}
try {
# ---------- repo: what's published is allowed to be ----------
if (On 'repo') {
  Push-Location $repo
  $tracked = git ls-files
  $bad = $tracked | Where-Object { $_ -match '\.(gb|gbc|gba|nds|sav)$' -or $_ -match '^\.claude/' -or $_ -match 'key1\.bin$' -or $_ -match '(^|/)state/' }
  T repo 'no games, saves, keys or private folders are tracked' (-not $bad) ($bad -join ', ')
  $recomp = $tracked | Where-Object { $_ -match '\.(3ds|cci|cia|cxi|o|obj)$' -or $_ -match '(^|/)[0-9A-Fa-f]{16}\.(dll|so)$' -or $_ -match '(^|/)((code\d+|natives)\.c|(m\d+_)?functions\.h)$' }
  T repo 'no 3DS dumps or recompiled game code are tracked' (-not $recomp) ($recomp -join ', ')
  $attr = git grep -il -E 'co-authored-by|claude-session|generated with claude' -- ':!tests/stable-check'
  T repo 'no attribution lines in the tree' (-not $attr) ($attr -join ', ')
  $msgs = git log -60 --format=%B | Select-String -Pattern 'co-authored-by|claude-session' -SimpleMatch:$false
  T repo 'no attribution lines in recent commits' (-not $msgs)
  # Git for Windows' sh, which usually isn't on PATH.
  # git.exe is in Git\cmd or, from Git Bash, Git\mingw64in: sh.exe is in Gitin either way.
  $gitDir = Split-Path (Split-Path (Get-Command git).Source); if ((Split-Path $gitDir -Leaf) -eq 'mingw64') { $gitDir = Split-Path $gitDir }
  $sh = Join-Path $gitDir 'bin\sh.exe'
  $removed = if (Test-Path $sh) { & $sh engines/gen1recomp/tools/nativemons/check-removed.sh 2>&1 | Select-Object -Last 1 } else { "no sh at $sh" }
  T repo 'Gen1Recomp proprietary launcher files are absent' ("$removed" -match '^OK') "$removed"
  $ba = Get-Content launcher\build-all.ps1 -Raw; $ay = Get-Content .github\actions\build-package\action.yml -Raw
  foreach ($pin in @(@('fulldexRelease','FULLDEX_RELEASE'), @('nativeplatRelease','NATIVEPLAT_RELEASE'), @('eidosRelease','EIDOS_RELEASE'), @('eidosSha256','EIDOS_SHA256'))) {
    $a = [regex]::Match($ba, '\$' + $pin[0] + "\s*=\s*'([^']+)'").Groups[1].Value; $b = [regex]::Match($ay, $pin[1] + ':\s*"([^"]+)"').Groups[1].Value
    T repo "$($pin[0]) pin matches in both build files" ($a -and $a -eq $b) "$a / $b"
  }
  $sub = git submodule status 2>&1 | Where-Object { $_ -match '^[+\-U]' }
  T repo 'submodules match their pins' (-not $sub) ($sub -join '; ')
  # A locally built launcher is by nature ahead of what's published, so these only mean something on a published package.
  if ($LauncherOverride) {
    foreach ($n in 'everything that ships is committed','nothing unpushed','the package came from a green dev build','nothing that ships changed since the package was built') { T repo $n 'skip' 'testing a local launcher' }
  } else {
    # What matters is the package: built from a green dev run, with nothing that ships changed since. The suite itself doesn't ship.
    $shipped = @('.', ':!tests')
    $dirty = git status --porcelain -- @shipped
    T repo 'everything that ships is committed' (-not $dirty) ($dirty -join '; ')
    $ahead = git rev-list --count origin/dev..HEAD 2>$null
    T repo 'nothing unpushed' ("$ahead" -eq '0') "$ahead ahead of origin/dev"
    $pkgRev = [regex]::Match(((Get-Content (Join-Path $app 'version.txt') -ErrorAction SilentlyContinue) -join ' '), 'revision=([0-9a-f]{40})').Groups[1].Value
    if (-not $pkgRev) {
      # (The package isn't unpacked until later: read its version.txt straight from the zip.)
      Add-Type -AssemblyName System.IO.Compression.FileSystem
      $z = [IO.Compression.ZipFile]::OpenRead($Package)
      try { $v = $z.Entries | Where-Object { $_.FullName -match '(^|/)version\.txt$' } | Select-Object -First 1; if ($v) { $r = New-Object IO.StreamReader($v.Open()); $pkgRev = [regex]::Match($r.ReadToEnd(), 'revision=([0-9a-f]{40})').Groups[1].Value; $r.Close() } } finally { $z.Dispose() }
    }
    # (Not --jq: Windows PowerShell drops the quotes inside it on the way to gh.)
    $runs = @(gh run list -R Hailey-Ross/nativeMons --branch dev --limit 20 --json conclusion,headSha 2>$null | ConvertFrom-Json)
    $built = $runs | Where-Object { $_.headSha -eq $pkgRev } | Select-Object -First 1
    T repo 'the package came from a green dev build' ($built -and $built.conclusion -eq 'success') "package $($pkgRev.Substring(0, [Math]::Min(8, $pkgRev.Length))): $(if ($built) { $built.conclusion } else { 'no run found' })"
    $since = if ($pkgRev) { git diff --name-only $pkgRev HEAD -- @shipped 2>$null } else { 'unknown' }
    T repo 'nothing that ships changed since the package was built' (-not $since) ($since -join ', ')
  }
  Pop-Location
}
# ---------- package ----------
Expand-Archive -LiteralPath $Package "$Work\unzipped"
$top = Get-ChildItem "$Work\unzipped" -Directory | Select-Object -First 1
Move-Item $top.FullName $app; Remove-Item "$Work\unzipped" -Recurse -Force
if (On 'package') {
  $side = "$Package.sha256"
  if (Test-Path -LiteralPath $side) { T package 'zip matches its published SHA-256' ((Get-Content -LiteralPath $side -Raw) -match (Get-FileHash -LiteralPath $Package -Algorithm SHA256).Hash) } else { T package 'zip matches its published SHA-256' 'skip' 'no .sha256 beside it' }
  foreach ($f in 'NativeMonsLauncher.exe','games.json','version.txt','LICENSE','README.md','love\lovec.exe','engines\gen1recomp\main.lua','engines\gen1recomp\LICENSE.MD','engines\fulldex\Pokemon Fulldex.exe','engines\fulldex\LICENSE-mGBA.txt','engines\nativeplat\nativeplat.exe','engines\eidos\eidos.exe','engines\eidos\portable.txt','engines\eidos\LICENSE','engines\eidos\LEGAL.md','engines\zakuro\zakuro.exe','engines\zakuro\nativemons-recomp.exe','tools\mon-bridge\mon-bridge.exe','tools\openhome\node.exe') {
    T package "has $f" (Test-Path (Join-Path $app $f))
  }
  $all = Get-ChildItem $app -Recurse -File -Force
  $bad = $all | Where-Object { $_.Extension -match '^\.(gb|gbc|gba|nds|sav)$' -or $_.Name -eq 'key1.bin' -or $_.FullName -match '\\\.claude\\' -or $_.FullName -match [regex]::Escape($app) + '\\state\\' }
  T package 'no games, saves, keys or state inside' (-not $bad) (($bad | Select-Object -First 5 | ForEach-Object Name) -join ', ')
  $recomp = $all | Where-Object { $_.FullName -notmatch [regex]::Escape($app) + '\\state\\' -and ($_.Extension -match '^\.(3ds|cci|cia|cxi|o|obj)$' -or $_.Name -match '^[0-9A-Fa-f]{16}\.(dll|so)$' -or $_.Name -match '^((code\d+|natives)\.c|(m\d+_)?functions\.h)$') }
  T package 'no 3DS dumps or recompiled game code inside' (-not $recomp) (($recomp | Select-Object -First 5 | ForEach-Object Name) -join ', ')
  $prop = $all | Where-Object { $_.Name -match '^(LauncherView|LauncherSettings|OnlinePanel|CartLabelArt|CartShape|LauncherMods)\.lua$' -or $_.FullName -match '\\assets\\(launcher|labels)\\' }
  T package 'no Gen1Recomp proprietary launcher files inside' (-not $prop) (($prop | Select-Object -First 5 | ForEach-Object Name) -join ', ')
  # .NET keeps its strings as UTF-16, which can start on an odd byte: read it both ways; the Rust launcher as UTF-8.
  $raw = [IO.File]::ReadAllBytes($exe)
  $text = [Text.Encoding]::Unicode.GetString($raw) + [Text.Encoding]::Unicode.GetString($raw, 1, $raw.Length - 1) + [Text.Encoding]::UTF8.GetString($raw)
  T package 'launcher carries the Gen1Recomp credit' ($text.Contains('BOIS CLUB GAMES, LLC') -and $text.Contains('github.com/bryanthaboi/gen1recomp'))
  $v = Get-Content (Join-Path $app 'version.txt') -ErrorAction SilentlyContinue
  T package 'version.txt has channel, build and revision' (($v -join ' ') -match 'channel=\S+ build=\d+ revision=[0-9a-f]{40}') ($v -join ' ')
  $games = Get-Content (Join-Path $app 'games.json') -Raw | ConvertFrom-Json
  T package 'games.json reads, with every game' (@($games).Count -ge 20 -or @($games.games).Count -ge 20)
}
if ($LauncherOverride) { Copy-Item -LiteralPath $LauncherOverride $exe -Force }
# Everything from here is isolated: its own state, its own LOVE saves, quiet and in a window.
New-Item -ItemType Directory -Force $st, "$Work\appdata" | Out-Null
$env:NATIVEMONS_STATE = $st; $env:APPDATA = "$Work\appdata"; $env:NATIVEMONS_TEST_QUIET = '1'; $env:SDL_AUDIODRIVER = 'dummy'; $env:SDL_AUDIO_DRIVER = 'dummy'; $env:ALSOFT_DRIVERS = 'null'
Set-Content "$st\rom-folders.txt" $RomFolder
Set-Content "$st\game-options.txt" "full=off`nvol=0"
if ($ArtFolder -and (Test-Path -LiteralPath $ArtFolder)) { Copy-Item -LiteralPath $ArtFolder "$st\game-art" -Recurse }
# Start as a player who has answered the one-time wallpaper question, so the walks begin on the home screen.
Set-Content "$st\wallpaper.txt" 'play'
# 3DSrecomp+Zakuro's one-time set-up question would stop the window walk: every 3DS title counts as asked.
Set-Content "$st\recomp-asked.txt" @('0004000000055D00','0004000000055E00','000400000011C400','000400000011C500','0004000000164800','0004000000175E00','00040000001B5000','00040000001B5100')
$saves = Join-Path $app 'engines\fulldex\saves'; New-Item -ItemType Directory -Force $saves | Out-Null
if ($SaveFolder) { Get-ChildItem -LiteralPath $SaveFolder -Filter *.sav -File | Copy-Item -Destination $saves }
# What a player adds after installing (3DS emulators, PC games, 3DS builds) and their saves, all as copies.
function CopyIn([string]$from, [string]$to, [string[]]$skip) { $a = @($from, $to, '/E', '/XJ', '/NFL', '/NDL', '/NJH', '/NJS', '/NC', '/NS', '/NP'); if ($skip) { $a += '/XD'; $a += $skip }; robocopy @a | Out-Null }
# Qt's saved window place (QWidget::saveGeometry, version 3), so an emulator opens on the test monitor.
function QtGeometry([Drawing.Rectangle]$r, [int]$screen, [int]$screenWidth) {
  $b = New-Object Collections.Generic.List[byte]
  function Be([long]$v, [int]$n) { for ($i = $n - 1; $i -ge 0; $i--) { $b.Add([byte](($v -shr (8 * $i)) -band 0xFF)) } }
  Be 0x01D9D0CB 4; Be 3 2; Be 0 2
  foreach ($k in 1..2) { Be $r.Left 4; Be $r.Top 4; Be ($r.Right - 1) 4; Be ($r.Bottom - 1) 4 }
  Be $screen 4; Be 0 1; Be 0 1; Be $screenWidth 4
  Be $r.Left 4; Be $r.Top 4; Be ($r.Right - 1) 4; Be ($r.Bottom - 1) 4
  '@ByteArray(' + (($b | ForEach-Object { '\x{0:x2}' -f $_ }) -join '') + ')'
}
$OnlyIds = @($Only | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
if ($EmulatorFolder) {
  foreach ($d in @(Get-ChildItem -LiteralPath $EmulatorFolder -Directory | Where-Object { Test-Path (Join-Path $_.FullName 'azahar.exe') })) {
    CopyIn $d.FullName (Join-Path $app "emulators\$($d.Name)") @('user')
    $ini = "$st\3ds\emu\$($d.Name)\config\qt-config.ini"; New-Item -ItemType Directory -Force (Split-Path $ini) | Out-Null
    $qt = @('[UI]', 'firstStart\default=false', 'firstStart=false')
    if ($script:testArea) {
      $all = [Windows.Forms.Screen]::AllScreens; $at = [array]::IndexOf(@($all | ForEach-Object { $_.DeviceName -like "*$script:testScreen" }), $true)
      $qt += 'UILayout\geometry=' + (QtGeometry (New-Object Drawing.Rectangle ($script:testArea.X + 60), ($script:testArea.Y + 60), 800, 700) $at $all[$at].Bounds.Width)
    }
    Set-Content $ini $qt
  }
  Set-Content "$st\3ds-games.txt" 'on'
  # "Update <emulator>?" never shows: the pinned update is marked "Do not remind me", as the launcher stores it.
  $src = [IO.File]::ReadAllText((Join-Path $repo 'launcher-rs\crates\nm-core\src\emu3ds.rs'))
  foreach ($m in [regex]::Matches($src, 'id: "(azahar\w*)"[^\n]*?tag: Some\("([^"]+)"\)')) { Set-Content "$st\emu-update-skipped-$($m.Groups[1].Value).txt" $m.Groups[2].Value }
}
if ($PcGameFolder) { foreach ($d in Get-ChildItem -LiteralPath $PcGameFolder -Directory) { if (-not $OnlyIds.Count -or $OnlyIds -contains $d.Name) { CopyIn $d.FullName (Join-Path $app "games\$($d.Name)") @('.git') } } }
if ($RecompFolder) { CopyIn $RecompFolder "$st\3ds\recomp" @('cache', 'work', 'work-quiet', 'zig-cache') }
if ($CtrSaveFolder) {
  foreach ($f in Get-ChildItem -LiteralPath $CtrSaveFolder -Filter *.main -File) {
    $m = "$st\3ds\saves\$($f.BaseName)"; New-Item -ItemType Directory -Force "$m\data" | Out-Null
    Copy-Item -LiteralPath $f.FullName "$m\data\main"; [IO.File]::WriteAllBytes("$m\metadata", [byte[]](0, 0, 4, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0))
  }
}
if ($PcSaveFolder) { foreach ($d in Get-ChildItem -LiteralPath $PcSaveFolder -Directory) { CopyIn $d.FullName "$st\saves\$($d.Name)" @() } }
# ---------- scan ----------
$found = @(); $romLines = @()
if ((On 'scan') -or (On 'play') -or (On 'window') -or (On 'snapshots') -or (On 'saves') -or (On 'sync')) {
  $s = Get-Date; $c = Launcher @('--roms', "$Report\roms.txt") 600
  $first = [int]((Get-Date) - $s).TotalSeconds
  $romLines = Get-Content "$Report\roms.txt" -ErrorAction SilentlyContinue
  $found = @($romLines | Where-Object { $_ -match '^(\S+) found=([1-9]\d*) ' } | ForEach-Object { $_ -match '^(\S+) ' | Out-Null; $Matches[1] })
  if (On 'scan') {
    T scan 'scan finishes' ($c -eq 0) "exit $c, ${first}s"
    T scan 'finds at least one game' ($found.Count -gt 0) "$($found.Count) games: $($found -join ' ')"
    $s = Get-Date; $c = Launcher @('--roms', "$Report\roms2.txt") 300; $second = [int]((Get-Date) - $s).TotalSeconds
    T scan 'a second scan gives the same answer' ((Get-Content "$Report\roms.txt" -Raw) -eq (Get-Content "$Report\roms2.txt" -Raw))
    T scan 'second scan uses the hash cache' ($second -le [Math]::Max(5, $first)) "${first}s then ${second}s"
    $dups = @($romLines | Where-Object { $_ -match 'copy=True' })
    T scan 'no engine folder copies counted as dumps' ($dups.Count -eq 0) "$($dups.Count)"
    $picks = @($found | Where-Object { Test-Path "$st\rom-$_.txt" })
    $multi = @($romLines | Where-Object { $_ -match '^\S+ found=([2-9]|\d\d)' } | ForEach-Object { ($_ -split ' ')[0] })
    T scan 'each game with several dumps remembers one' (@($multi | Where-Object { $picks -notcontains $_ }).Count -eq 0) "$($multi -join ' ')"
    Remove-Item "$Report\roms2.txt" -ErrorAction SilentlyContinue
  }
}
# ---------- snapshots: every screen draws ----------
if (On 'snapshots') {
  $sample = if ($Full) { $found } else { @('red','crystal','firered','platinum','black') | Where-Object { $found -contains $_ } }
  $screens = @('main','splash','games','folders','credits','sprites','updatebanner','controls-3') + @($sample | ForEach-Object { "main:$_"; "gamepage:$_"; "saves:$_" })
  $screens += @($romLines | Where-Object { $_ -match '^\S+ found=([2-9]|\d\d)' } | ForEach-Object { 'roms:' + ($_ -split ' ')[0] } | Select-Object -First $(if ($Full) { 99 } else { 1 }))
  $failed = @(); $todo = New-Object Collections.Queue; $screens | ForEach-Object { $todo.Enqueue($_) }; $busy = @(); $n = 0
  while ($todo.Count -or $busy.Count) {
    while ($busy.Count -lt $Jobs -and $todo.Count) {
      $scr = $todo.Dequeue(); $png = "$Report\shots\" + ($scr -replace ':', '-') + '.png'; $n++
      $busy += [pscustomobject]@{ Scr = $scr; Png = $png; P = (Spawn "--snapshot `"$png`" $scr 600x1000" "$Work\snap$n"); T = Get-Date }
    }
    Start-Sleep -Milliseconds 200
    foreach ($b in @($busy | Where-Object { $_.P.HasExited -or ((Get-Date) - $_.T).TotalSeconds -gt 90 })) {
      $c = if ($b.P.HasExited) { $b.P.ExitCode } else { try { $b.P.Kill() } catch { }; -999 }
      $colours = 0; if (Test-Path $b.Png) { try { $colours = [StableWin]::Colours($b.Png) } catch { } }
      if ($c -ne 0 -or $colours -lt 4) { $failed += "$($b.Scr)(exit $c, colours $colours)" }
      $busy = @($busy | Where-Object { $_ -ne $b })
    }
  }
  T snapshots "$($screens.Count) screens draw" ($failed.Count -eq 0) ($failed -join ', ')
}
# ---------- recomp: 3DSrecomp+Zakuro's tools and the 3DS header fixer, with no window and no dump ----------
if (On 'recomp') {
  $zk = Join-Path $app 'engines\zakuro'
  $help = & "$zk\zakuro.exe" --help 2>&1 | Out-String
  T recomp 'Zakuro takes --fullscreen' ($help -match '--fullscreen') ''
  T recomp 'Zakuro takes --state-save and --state-load (quick start)' ($help -match '--state-save' -and $help -match '--state-load') ''
  # The shared lists from the nativemons-hints branch: each download is checked against index.txt.
  $r = "$Work\hints.txt"; $null = Launcher @('--recomp-hints', $r); $hr = Get-Content $r -Raw
  T recomp 'shared Zakuro findings download from their branch' ($hr -match '^ok .*\.hints=') $hr
  $junk = "$Work\0004000000164800.dll"; Set-Content $junk 'not a library'
  $o = & "$zk\nativemons-recomp.exe" check $junk 2>&1 | Out-String
  T recomp 'a library this Zakuro cannot run counts as outdated' ($LASTEXITCODE -eq 3 -and $o -match 'outdated') "exit $LASTEXITCODE $o"
  # A dump with only its game part, decrypted but still marked encrypted (crypto method 1, no NoCrypto).
  $b = New-Object byte[] 0x800
  [Text.Encoding]::ASCII.GetBytes('NCSD').CopyTo($b, 0x100); [BitConverter]::GetBytes([uint32]1).CopyTo($b, 0x120); [BitConverter]::GetBytes([uint32]3).CopyTo($b, 0x124)
  [Text.Encoding]::ASCII.GetBytes('NCCH').CopyTo($b, 0x300); $b[0x38B] = 1
  [BitConverter]::GetBytes([uint32]1).CopyTo($b, 0x3A0); [BitConverter]::GetBytes([uint32]1).CopyTo($b, 0x3A4); [Text.Encoding]::ASCII.GetBytes('.code').CopyTo($b, 0x400)
  [BitConverter]::GetBytes([uint32]2).CopyTo($b, 0x3B0); [BitConverter]::GetBytes([uint32]1).CopyTo($b, 0x3B4); [Text.Encoding]::ASCII.GetBytes('IVFC').CopyTo($b, 0x600)
  $dump = "$Work\header-test.3ds"; [IO.File]::WriteAllBytes($dump, $b); $h0 = (Get-FileHash $dump).Hash
  $r = "$Work\header.txt"
  $null = Launcher @('--3ds-header', $r, $dump, 'check'); $c1 = Get-Content $r -Raw
  $null = Launcher @('--3ds-header', $r, $dump, 'fix'); $c2 = Get-Content $r -Raw
  $null = Launcher @('--3ds-header', $r, $dump, 'check'); $c3 = Get-Content $r -Raw
  $null = Launcher @('--3ds-header', $r, $dump, 'undo'); $c4 = Get-Content $r -Raw
  T recomp 'header fixer finds the 2 bytes' ($c1 -match '^needs 38B:01>00 38F:00>04') $c1
  T recomp 'header fixer fixes, then has nothing to do' ($c2 -eq 'ok' -and $c3 -eq 'fine') "$c2 / $c3"
  T recomp 'undo puts the dump back byte for byte' ($c4 -eq 'ok' -and (Get-FileHash $dump).Hash -eq $h0) $c4
  $b[0x600] = 0x5A; [IO.File]::WriteAllBytes($dump, $b)
  $null = Launcher @('--3ds-header', $r, $dump, 'fix'); $c5 = Get-Content $r -Raw
  T recomp 'a dump still encrypted is left alone' ($c5 -match 'still encrypted' -and (Get-FileHash $dump).Hash -ne $h0 -and [IO.File]::ReadAllBytes($dump)[0x38B] -eq 1) $c5
  Remove-Item $junk, $dump, $r -ErrorAction SilentlyContinue
}
# ---------- saves ----------
if (On 'saves') {
  # A session on one engine, then play on another: the save hand-overs themselves, on copies, with no game started.
  foreach ($pair in @(@('platinum','nativeplat','Pt'), @('black','eidos','B'))) {
    $id, $en, $ver = $pair; $mine = Join-Path $saves "$id.sav"; $putBack = "$Work\keep-$id.sav"; $o = "$Work\hand.txt"; $name = "$id, $en then another engine"
    # This run's own copy of a real save when there is one (put back after), else a made-up one: the bridge makes none for Gen 3 and 4.
    if (Test-Path -LiteralPath $mine) { Copy-Item -LiteralPath $mine $putBack -Force }
    if (-not (Test-Path $putBack) -or (IsBlank $mine) -or (Bridge check $mine).Code -ne 0) {
      if ((Bridge fixture $mine $ver 'intl').Code -ne 0) { T saves "${name}: save hand-overs" 'skip' 'no healthy save of this game to try it with'; if (Test-Path $putBack) { Move-Item -LiteralPath $putBack $mine -Force }; continue }
    }
    function Hand([string[]]$verb) { Remove-Item $o -ErrorAction SilentlyContinue; [void](Launcher (@('--saves',$id,$o) + $verb) 180); if (Test-Path $o) { (Get-Content $o -Raw).Split("`n")[0].Trim() } else { 'no result' } }
    function Kept([string]$hash) { [bool]@(Get-ChildItem "$st\save-backups\$id" -Recurse -Filter *.sav -File -ErrorAction SilentlyContinue | Where-Object { (Sha $_.FullName) -eq $hash }).Count }
    # As if the player had saved: a byte the game doesn't use, so the save still checks out.
    function Played([string]$f, [int]$n) { $d = [IO.File]::ReadAllBytes($f); $d[$d.Length - 1] = ($d[$d.Length - 1] + $n) -band 0xFF; [IO.File]::WriteAllBytes($f, $d); Sha $f }
    $wasParallel = $env:NATIVEMONS_TEST_PARALLEL; $env:NATIVEMONS_TEST_PARALLEL = '1'
    $a = Sha $mine; $r = Hand 'hand',$en; $slot = if (Test-Path "$o.slot") { (Get-Content "$o.slot" -Raw).Trim() } else { '' }
    $given = $slot -and (Test-Path -LiteralPath $slot) -and (Sha $slot) -eq $a
    T saves "${name}: $en is given the shared save" $given $r
    if ($given) {
      $b = Played $slot 1; $r = Hand 'take',$en
      T saves "${name}: what it saved becomes the shared save, the one before is kept" ((Sha $mine) -eq $b -and (Kept $a)) $r
      [void](Hand 'hand',$en); $c = Played $slot 2; $r = Hand 'before-play'
      T saves "${name}: after a cut-off session, its save comes in before the next game" ((Sha $mine) -eq $c -and (Kept $b)) $r
      [void](Hand 'before-play'); T saves "${name}: a second time changes nothing" ((Sha $mine) -eq $c)
      [void](Hand 'hand',$en); $d = Played $slot 3; $e2 = Played $mine 4; $r = Hand 'before-play'
      T saves "${name}: a newer shared save stays, and the cut-off one is kept" ((Sha $mine) -eq $e2 -and (Kept $d)) $r
      [void](Hand 'hand',$en); $x = [IO.File]::ReadAllBytes($slot); for ($i = 0; $i -lt $x.Length; $i += 7) { $x[$i] = $x[$i] -bxor 0x5A }; [IO.File]::WriteAllBytes($slot, $x); $x = Sha $slot; $r = Hand 'take',$en
      T saves "${name}: a damaged save never goes into use, and is kept" ((Sha $mine) -eq $e2 -and (Kept $x)) $r
      Remove-Item -LiteralPath $slot -ErrorAction SilentlyContinue
      # Importing over it: one wrong byte (it still opens, its checksum doesn't match) is refused, a healthy file goes in, and the replaced save can be restored.
      $in = "$Work\import-$id.sav"; $x = [IO.File]::ReadAllBytes($mine); $x[0x100] = $x[0x100] -bxor 1; [IO.File]::WriteAllBytes($in, $x)
      $opens = (Bridge info $in).Code -eq 0; $r = Hand 'import-file',$in
      T saves "${name}: importing a damaged save that still opens is refused" ($opens -and (Sha $mine) -eq $e2 -and $r -match 'failed its check') "opens=$opens $r"
      Copy-Item -LiteralPath $mine $in -Force; $i2 = Played $in 5; $r = Hand 'import-file',$in
      T saves "${name}: importing a healthy save replaces it, and keeps the one before" ((Sha $mine) -eq $i2 -and (Kept $e2) -and (Sha $in) -eq $i2) $r
      $old = @(Get-ChildItem "$st\save-backups\$id" -Filter *.sav -File | Where-Object { (Sha $_.FullName) -eq $e2 })[0]
      if ($old) { $r = Hand 'restore',$old.FullName } else { $r = 'no backup in the game''s own folder' }
      T saves "${name}: restoring that backup brings it back" ((Sha $mine) -eq $e2 -and (Kept $i2)) $r
      Remove-Item -LiteralPath $in -ErrorAction SilentlyContinue
    }
    $env:NATIVEMONS_TEST_PARALLEL = $wasParallel
    Remove-Item -LiteralPath $mine, $o, "$o.slot" -ErrorAction SilentlyContinue
    Remove-Item "$st\save-sync\$id-$en.txt" -ErrorAction SilentlyContinue
    if (Test-Path $putBack) { Move-Item -LiteralPath $putBack $mine -Force }
  }
  $sv = @(Get-ChildItem $saves -Filter *.sav -File -ErrorAction SilentlyContinue)
  if ($sv.Count -eq 0) { T saves 'save tests' 'skip' 'no -SaveFolder' } else {
    $official = @((Get-Content (Join-Path $app 'games.json') -Raw -Encoding UTF8 | ConvertFrom-Json) | ForEach-Object { $_.save } | Where-Object { $_ })
    foreach ($f in $sv) {
      if (IsBlank $f.FullName) { T saves "$($f.Name)" 'skip' 'blank: never saved in-game'; continue }
      $h = Sha $f.FullName
      # A romhack's save only has to read, as the launcher judges it (SaveGuard.Problem): hacks break the original's checksums.
      if ($official -notcontains $f.Name) {
        $r = Bridge info $f.FullName; $d = [IO.File]::ReadAllBytes($f.FullName); $signed = 0
        if ($d.Length -ge 0x20000) { for ($s = 0; $s -lt 32; $s++) { if ([BitConverter]::ToUInt32($d, $s * 0x1000 + 0xFF8) -eq 0x08012025) { $signed++ } } }
        T saves "$($f.Name) (romhack): reads, or holds a whole save" ($r.Code -eq 0 -or $signed -ge 14) "info $($r.Code), $signed signed sectors"
        T saves "$($f.Name): checks leave it untouched" ($h -eq (Sha $f.FullName))
        continue
      }
      $r = Bridge check $f.FullName; if ($r.Code -eq 0) { $a = Bridge summary $f.FullName; $b = Bridge compare $f.FullName $f.FullName }
      T saves "$($f.Name): reads, passes checks, equals itself" ($r.Code -eq 0 -and $a.Code -eq 0 -and $b.Code -eq 0) "check $($r.Code)"
      T saves "$($f.Name): checks leave it untouched" ($h -eq (Sha $f.FullName))
    }
    $plat = Join-Path $saves 'platinum.sav'
    if (Test-Path $plat) {
      $port = "$Work\port.bin"; $back = "$Work\back.sav"
      [void](Launcher @('--platinum-convert','to-port',$plat,$port) 60); [void](Launcher @('--platinum-convert','to-ds',$port,$back) 60)
      $r = if (Test-Path $back) { Bridge compare $plat $back } else { [pscustomobject]@{ Code = 99 } }
      T saves 'Platinum: to the old port format and back keeps the same Pokemon and trainer' ($r.Code -eq 0) "compare $($r.Code)"
    }
    # Several saves, on the first game with one.
    $g = @($found | Where-Object { Test-Path (Join-Path $saves "$_.sav") }) | Select-Object -First 1
    if ($g) {
      $m = Join-Path $saves "$g.sav"; $h = Sha $m; $o = "$Work\sets.txt"
      $c1 = Launcher @('--saves',$g,$o,'new','Stable test') 120; $after = (Get-Content $o -Raw)
      $c2 = Launcher @('--saves',$g,$o,'use','1') 120
      T saves "${g}: new save, then back to the first" ($c1 -eq 0 -and $c2 -eq 0 -and (Sha $m) -eq $h) "exits $c1 $c2; $($after -replace '\s+',' ')"
      $c3 = Launcher @('--saves',$g,$o,'copy','1') 120; $setList = Get-Content $o -Raw
      T saves "${g}: copy a save" ($c3 -eq 0) ($setList -replace '\s+',' ')
      $c4 = Launcher @('--saves',$g,$o,'delete','2') 120
      T saves "${g}: delete another, and the one in use stays the same" ($c4 -eq 0 -and (Sha $m) -eq $h) "exit $c4"
      $x = "$Work\export"; $c5 = Launcher @('--export',$g,'plain',$x) 120
      $file = @(Get-ChildItem $x -Filter *.sav -ErrorAction SilentlyContinue | Select-Object -First 1)
      T saves "${g}: plain export" ($c5 -eq 0 -and $file.Count -eq 1) "exit $c5"
      if ($file.Count -eq 1) { $r = Bridge compare $m $file[0].FullName; T saves "${g}: export holds the same save" ($r.Code -eq 0) "compare $($r.Code)" }
    }
    # A real move between copies, from a save with something boxed to the next readable one.
    $real = @($sv | Where-Object { $_.Name -notmatch 'rocket' -and -not (IsBlank $_.FullName) })
    $source = $real | Where-Object { @((Bridge list $_.FullName).Out | Where-Object { $_ -match '^\d+\t\d+\t' }).Count -gt 0 } | Select-Object -First 1
    $target = $real | Where-Object { $source -and $_.Name -ne $source.Name } | Select-Object -First 1
    if ($source -and $target) {
      $f2 = "$Work\from.sav"; $t2 = "$Work\to.sav"; Copy-Item $source.FullName $f2; Copy-Item $target.FullName $t2
      $name = "move a Pokemon, $($source.BaseName) to $($target.BaseName)"
      (Bridge list $f2).Out | Where-Object { $_ -match '^(\d+)\t(\d+)\t' } | Select-Object -First 1 | Out-Null
      $mon = (Bridge list $f2).Out | Where-Object { $_ -match '^\d+\t\d+\t' } | Select-Object -First 1
      $mon -match '^(\d+)\t(\d+)\t' | Out-Null; $box = $Matches[1]; $slot = $Matches[2]
      $before = @((Bridge list $t2).Out | Where-Object { $_ -match '^\d+\t\d+\t' }).Count
      $r = Bridge move $f2 $box $slot $t2 "$Work\move-backups"
      $nowCount = @((Bridge list $t2).Out | Where-Object { $_ -match '^\d+\t\d+\t' }).Count
      if ($r.Code -eq 2) { T saves $name 'skip' 'this Pokemon needs a choice of moves' }
      else {
        T saves "$name, with a backup" ($r.Code -eq 0 -and $nowCount -eq $before + 1 -and (Test-Path "$Work\move-backups")) "exit $($r.Code), boxes $before to $nowCount"
        T saves 'the save moved to passes checks' ((Bridge check $t2).Code -eq 0)
        T saves 'the save moved from passes checks' ((Bridge check $f2).Code -eq 0)
      }
    } else { T saves 'move a Pokemon' 'skip' 'needs a save with a boxed Pokemon and another save' }
  }
  # Game Boy region, name, Egg and read-back checks, on saves mon-bridge makes itself (never the player's). Each made
  # save holds a nicknamed Pikachu (ピカ or SPARKY) in box 1 slot 0, Gen 2 a Togepi Egg in slot 1, then a Rattata.
  $gb = "$Work\gb-saves"; Remove-Item -Recurse -Force $gb -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force $gb | Out-Null
  # mon-bridge writes UTF-8: the Japanese names must come through as written.
  $outEnc = [Console]::OutputEncoding; [Console]::OutputEncoding = [Text.Encoding]::UTF8
  $kinds = @('YW-jp','YW-intl','C-jp','C-intl','B-jp','B-intl'); $bad = @()
  foreach ($k in $kinds) { $v, $r = $k -split '-'; if ((Bridge fixture "$gb\$k.sav" $v $r).Code -ne 0) { $bad += $k } }
  T saves 'Game Boy checks: test saves made and pass checks' ($bad.Count -eq 0) ($bad -join ', ')
  if ($bad.Count -eq 0) {
    $script:gbN = 0
    function GbMove([string]$from, [int]$slot, [string]$to, [switch]$Spoil) {
      $script:gbN++; $f = "$gb\$script:gbN-from-$from.sav"; $t = "$gb\$script:gbN-to-$to.sav"
      Copy-Item "$gb\$from.sav" $f; Copy-Item "$gb\$to.sav" $t; $h1 = Sha $f; $h2 = Sha $t
      if ($Spoil) { $env:NATIVEMONS_TEST_SPOIL_MOVE = '1' }
      try { $r = Bridge move $f 0 $slot $t "$gb\backups" } finally { Remove-Item Env:NATIVEMONS_TEST_SPOIL_MOVE -ErrorAction SilentlyContinue }
      $line = (@($r.Out | Where-Object { $_ -match '^(ok|nope)\t' }) -join ' ') -replace '\t', ' '
      $rows = @((Bridge list $t).Out | Where-Object { $_ -match '^\d+\t\d+\t' })
      [pscustomobject]@{ Code = $r.Code; Line = $line; Same = ((Sha $f) -eq $h1 -and (Sha $t) -eq $h2); To = $t; From = $f; Rows = $rows }
    }
    $m = GbMove 'YW-jp' 0 'YW-intl'
    T saves 'Game Boy checks: Japanese to international is refused, both saves untouched' ($m.Code -eq 2 -and $m.Line -match 'Japanese' -and $m.Same) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'C-intl' 0 'C-jp'
    T saves 'Game Boy checks: international to Japanese is refused, both saves untouched' ($m.Code -eq 2 -and $m.Line -match 'Japanese' -and $m.Same) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'YW-jp' 0 'C-jp'; $fromRows = @((Bridge list $m.From).Out | Where-Object { $_ -match '^\d+\t\d+\t' })
    $ok = $m.Code -eq 0 -and @($m.Rows | Where-Object { $_ -match "`tPikachu`tピカ`t" }).Count -eq 2 -and $fromRows.Count -eq 1 -and (Bridge check $m.To).Code -eq 0 -and (Bridge check $m.From).Code -eq 0
    T saves 'Game Boy checks: Japanese Yellow to Japanese Crystal moves, names intact' $ok "exit $($m.Code): $($m.Line)"
    $egg = @((Bridge list "$gb\C-intl.sav").Out | Where-Object { $_ -match '^0\t1\t' })
    T saves 'Game Boy checks: a Gen 2 Egg lists as Egg, dex 0' ($egg.Count -eq 1 -and $egg[0] -match '^0\t1\tEgg\t\t\d+\t[^\t]*\t0\t') ($egg -join ' ')
    $m = GbMove 'C-intl' 1 'C-intl'
    T saves 'Game Boy checks: an Egg moves between Gen 2 saves and stays an Egg' ($m.Code -eq 0 -and @($m.Rows | Where-Object { $_ -match '^\d+\t\d+\tEgg\t' }).Count -eq 2) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'C-intl' 1 'YW-intl'
    T saves 'Game Boy checks: an Egg to Gen 1 is refused, both saves untouched' ($m.Code -eq 2 -and $m.Line -match 'Egg' -and $m.Same) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'B-jp' 0 'C-intl'
    T saves "Game Boy checks: a name the game can't show is refused" ($m.Code -eq 2 -and $m.Line -match "can't show" -and $m.Same) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'B-intl' 0 'C-jp'
    T saves 'Game Boy checks: a name too long for the game is refused' ($m.Code -eq 2 -and $m.Line -match 'has 6 letters' -and $m.Same) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'B-jp' 0 'C-jp'
    T saves 'Game Boy checks: Japanese Black to Japanese Crystal moves, names intact' ($m.Code -eq 0 -and @($m.Rows | Where-Object { $_ -match "`tPikachu`tピカ`t" }).Count -eq 2) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'C-intl' 0 'B-intl'
    T saves 'Game Boy checks: Crystal to Black moves and reads back' ($m.Code -eq 0 -and @($m.Rows | Where-Object { $_ -match "`tPikachu`tSPARKY`t" }).Count -eq 2) "exit $($m.Code): $($m.Line)"
    $m = GbMove 'YW-intl' 0 'C-intl' -Spoil
    T saves 'Game Boy checks: a record that reads back wrong undoes the move' ($m.Code -eq 2 -and $m.Line -match 'read back' -and $m.Same) "exit $($m.Code): $($m.Line)"
  }
  [Console]::OutputEncoding = $outEnc
  Remove-Item -Recurse -Force $gb -ErrorAction SilentlyContinue
}
# ---------- play: every game, on every engine it has ----------
if (On 'play') {
  $matrix = @()
  $gameInfo = [ordered]@{}; foreach ($gm in (Get-Content (Join-Path $app 'games.json') -Raw -Encoding UTF8 | ConvertFrom-Json)) { $gameInfo[$gm.id] = $gm }
  foreach ($l in $romLines) {
    # A 3DS game: on 3DSrecomp+Zakuro once built, and on each 3DS emulator there (Azahar opens decrypted dumps only).
    $c = [regex]::Match($l, '^(\S+) .* \| 3ds=(.+?) enc=(\w+) emu=')
    if ($c.Success) {
      $id = $c.Groups[1].Value; $ctr = "$($gameInfo[$id].ctr)".ToUpper()
      if ($ctr -and (Test-Path "$st\3ds\recomp\$ctr.dll")) { $matrix += ,@($id, 'recomp', $false) }
      foreach ($e in 'azaharplus', 'azahar') { if ((Test-Path (Join-Path $app "emulators\$e\azahar.exe")) -and -not ($e -eq 'azahar' -and $c.Groups[3].Value -eq 'True')) { $matrix += ,@($id, $e, $false) } }
      continue
    }
    if ($l -notmatch '^(\S+) found=[1-9]') { continue }
    $id = $Matches[1]
    $m = [regex]::Match($l, 'fulldex=(.*?) \| gen1=(.*?) \| nativeplat=(.*?) \|')
    $enc = $false; $i = [array]::IndexOf($romLines, $l) + 1
    while ($i -lt $romLines.Count -and $romLines[$i].StartsWith('    ')) { if ($romLines[$i] -match 'enc=True' -and $romLines[$i].Contains($m.Groups[1].Value) -and $m.Groups[1].Value) { $enc = $true }; $i++ }
    if ($m.Groups[1].Value) { $matrix += ,@($id, 'fulldex', $enc) }
    if ($m.Groups[2].Value) { $matrix += ,@($id, 'gen1', $false) }
    if ($m.Groups[3].Value) { $matrix += ,@($id, 'nativeplat', $false) }
    if ($l -match '\| eidos=[^|\s]') { $matrix += ,@($id, 'eidos', $false) }
    if ($id -eq 'platinum' -and $m.Groups[1].Value) { $matrix += ,@($id, 'port', $false) }
  }
  # PC games the launcher keeps in its games folder.
  foreach ($gm in $gameInfo.Values) { if ($gm.pc -and (Test-Path (Join-Path $app "games\$($gm.pc)"))) { $matrix += ,@($gm.id, 'pc', $false) } }
  # From the command line "-Only a,b" arrives as one string.
  $Only = @($Only | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  if ($Only.Count) {
    $matrix = @($matrix | Where-Object { $Only -contains $_[0] })
    if (-not $matrix.Count) { T play "-Only matched a game" $false "no game found for: $($Only -join ', ')" }
  }
  elseif (-not $Full) {
    $ds = @('diamond','pearl','platinum','heartgold','soulsilver','black','white','black2','white2')
    $kinds = @{}; $pickRows = @()
    foreach ($row in $matrix) { $k = $row[1] + $(if ($row[1] -eq 'fulldex') { if ($ds -contains $row[0]) { '-ds' } else { '-gba' } }); if (-not $kinds.ContainsKey($k) -and -not $row[2]) { $kinds[$k] = 1; $pickRows += ,$row } }
    $matrix = $pickRows
  }
  $Engines = @($Engines | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  if ($Engines.Count) { $matrix = @($matrix | Where-Object { $Engines -contains $_[1] }) }
  # One lane: a second only waited, as a launcher won't start a game while another of the same app folder runs. Each row
  # gets a fresh launcher, closed after its check (user, 2026-11-27), and is handed its game the way a shortcut started
  # while the launcher is open does: --play to a second start in the same state folder, which passes it on and exits. Never one game twice at once: its engines
  # share a save.
  # eidos only loads a save whose footer names its size, as the game writes it; the bridge's fixture leaves that empty.
  foreach ($row in @($matrix | Where-Object { $_[1] -eq 'eidos' })) {
    $f = Join-Path $saves "$($gameInfo[$row[0]].save)"; if (Test-Path -LiteralPath $f) { continue }
    if ((Bridge fixture $f $(if ($row[0] -eq 'white') { 'W' } else { 'B' }) 'intl').Code -ne 0) { continue }
    $d = [IO.File]::ReadAllBytes($f); [BitConverter]::GetBytes([uint32]0x23F9C).CopyTo($d, 0x23F90); [IO.File]::WriteAllBytes($f, $d)
  }
  ClearGames
  $todo = New-Object Collections.ArrayList; foreach ($row in $matrix) { [void]$todo.Add($row) }
  $lanes = New-Object Collections.ArrayList
  # Idle: its log's last screen line is a page, not a job (a game or a task running).
  function LaneIdle([object]$l) { $last = @(Get-Content "$($l.Dir)\test.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match '^(\d+\||job$)' }) | Select-Object -Last 1; return [bool]($last -and $last -ne 'job') }
  function NewLane([int]$n) {
    $dir = "$Work\lane$n"; Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
    robocopy $st "$dir\state" /E /XD (Join-Path $st 'game-art') /NFL /NDL /NJH /NJS /NC /NS /NP | Out-Null
    # Quick start keeps the last game waiting in the background: in a launcher kept open, that window would pass for
    # the game asked for (SoulSilver for Platinum, 2026-11-15).
    Set-Content "$dir\state\quick-start.txt" 'off'
    $l = [pscustomobject]@{ N = $n; Dir = $dir; P = $null; Born = @{}; Seen = $false; Busy = $false; Id = ''; En = ''; Name = ''; T = $null; Limit = 0; Steady = $null; Took = 0; Game = $null; Title = ''; Shot = $null; Picture = 0; Closing = $null; Before = $null; Asked = $false; Note = '' }
    $l.P = Spawn '' $dir
    $t0 = Get-Date; while (-not (LaneIdle $l) -and -not $l.P.HasExited -and ((Get-Date) - $t0).TotalSeconds -lt 600) { Start-Sleep 1 }
    $l
  }
  function KillGames([object]$l) { foreach ($i in @($l.Born.Keys)) { if ([int]$i -eq $l.P.Id) { continue }; try { $q = Get-Process -Id $i -ErrorAction Stop; if (-not $q.HasExited) { $q.Kill() } } catch { } } }
  # One launcher plays the whole list and stays open between rows (user, 2026-12-02; replaces 2026-11-27's launcher per row).
  function CloseLane([object]$l) { try { if (-not $l.P.HasExited) { [void]$l.P.CloseMainWindow(); if (-not $l.P.WaitForExit(15000)) { $l.P.Kill() } } } catch { }; KillGames $l }
  function Done([object]$l, $ok, [string]$detail) { T play $l.Name $ok $detail; KillGames $l; $l.Busy = $false; $l.Shot = $null; $l.Closing = $null; $l.Game = $null }
  # The save hand-off of a 3DS game (copied into its emulator, collected after) and a PC game (backed up before).
  function EmuId([string]$en) { if ($en -eq 'recomp') { 'zakuro' } else { $en } }
  function EmuCopy([object]$l, [string]$id, [string]$en) {
    $ctr = "$($gameInfo[$id].ctr)"; if (-not $ctr) { return $null }
    if ($en -eq 'recomp') { return "$($l.Dir)\state\3ds\emu\zakuro\user\savedata\$($ctr.ToUpper())\main" }
    $z = '0' * 32; "$($l.Dir)\state\3ds\emu\$en\sdmc\Nintendo 3DS\$z\$z\title\$($ctr.Substring(0, 8).ToLower())\$($ctr.Substring(8).ToLower())\data\00000001\main"
  }
  function Notices([object]$l) { @(Get-Content "$($l.Dir)\test.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match '^\d+\|About your save$' }).Count }
  function SaveState([object]$l, [string]$id, [string]$en) {
    $s = @{ Kind = ''; Hash = $null; Files = @{}; Notices = (Notices $l); Hurt = $false }
    if ($en -in 'recomp','azahar','azaharplus') { $s.Kind = '3ds'; $f = "$($l.Dir)\state\3ds\saves\$id\data\main"; if (Test-Path -LiteralPath $f) { $s.Hash = Sha $f } }
    elseif ($en -eq 'eidos') { $s.Kind = 'eidos'; $f = Join-Path $saves "$($gameInfo[$id].save)"; if (Test-Path -LiteralPath $f) { $s.Hash = Sha $f; $s.Bytes = [IO.File]::ReadAllBytes($f); $s.File = $f } }
    elseif ($en -eq 'pc') { $s.Kind = 'pc'; Get-ChildItem "$($l.Dir)\state\saves\$id" -Filter *.rxdata -File -ErrorAction SilentlyContinue | ForEach-Object { $s.Files[$_.Name] = Sha $_.FullName } }
    $s
  }
  # While the game runs, its emulator's copy of the save is damaged, as a bad write would: it must never come back into use.
  function HurtCopy([object]$l) {
    # eidos: its slot gets a save that differs in the unused last byte, as if the player had saved. It must come back into use.
    if ($l.Before.Kind -eq 'eidos' -and $l.Before.Hash) {
      $f = Join-Path $app "engines\eidos\userdata\profiles\$($gameInfo[$l.Id].eidos)\saves\pokeblack.sav"; if (-not (Test-Path -LiteralPath $f)) { return }
      $l.Before.Same = (Sha $f) -eq $l.Before.Hash
      $d = [IO.File]::ReadAllBytes($f); $d[$d.Length - 1] = $d[$d.Length - 1] -bxor 1; [IO.File]::WriteAllBytes($f, $d); $l.Before.New = Sha $f; return
    }
    if ($l.Before.Kind -ne '3ds' -or -not $l.Before.Hash) { return }
    $f = EmuCopy $l $l.Id $l.En; if (-not $f -or -not (Test-Path -LiteralPath $f)) { return }
    $d = [IO.File]::ReadAllBytes($f); for ($i = 0x100; $i -lt 0x1100; $i++) { $d[$i] = $d[$i] -bxor 0x5A }; [IO.File]::WriteAllBytes($f, $d); $l.Before.Hurt = $true
  }
  # The update question is marked answered beforehand; if it still shows, the row ends at once with no key pressed:
  # "Update, then play" would download and run a build.
  function UpdateAsked([object]$l) {
    $page = @(Get-Content "$($l.Dir)\test.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match '^(\d+\||job$)' }) | Select-Object -Last 1
    if ("$page" -notmatch '^\d+\|Update (AzaharPlus|Azahar)\?$') { return $false }
    Done $l $false "stopped on ""$($page -replace '^\d+\|')"": the do-not-remind state wasn't taken"; return $true
  }
  function AfterChecks([object]$l, [Collections.ArrayList]$out) {
    $b = $l.Before; $name = $l.Name; $id = $l.Id; $bk = "$($l.Dir)\state\save-backups\$id"
    if ($b.Kind -eq '3ds' -and $b.Hash) {
      $main = "$($l.Dir)\state\3ds\saves\$id\data\main"; $now = if (Test-Path -LiteralPath $main) { Sha $main } else { 'gone' }
      [void]$out.Add(@("${name}: the save in use is still the one from before", ($now -eq $b.Hash), $(if ($now -ne $b.Hash) { "changed: $now" })))
      $e = EmuId $l.En; $files = @(Get-ChildItem $bk -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object Name)
      if ($b.Hurt) {
        $kept = @($files | Where-Object { $_ -like "*from-$e*damaged*" }); $copy = EmuCopy $l $id $l.En; $told = (Notices $l) -gt $b.Notices
        [void]$out.Add(@("${name}: the damaged save it wrote went to the backups, not into use", ($kept.Count -gt 0 -and $now -eq $b.Hash -and -not (Test-Path -LiteralPath $copy)), "$($kept.Count) marked damaged, emulator copy $(if (Test-Path -LiteralPath $copy) { 'left' } else { 'removed' })"))
        [void]$out.Add(@("${name}: the player is told about the refused save", $told, ''))
      } else { [void]$out.Add(@("${name}: damaged save test", 'skip', 'the emulator had no copy of the save to damage')) }
      $session = "$($l.Dir)\state\3ds\emu\$e\nativemons-session.txt"; $link = if ($l.En -eq 'recomp') { $null } else { Join-Path $app "emulators\$($l.En)\user" }
      $linked = $link -and (Test-Path -LiteralPath $link)
      [void]$out.Add(@("${name}: backed up before play, hand-off cleaned up", (@($files | Where-Object { $_ -like '*before-play*' }).Count -gt 0 -and -not (Test-Path -LiteralPath $session) -and -not $linked), "session marker $(if (Test-Path -LiteralPath $session) { 'left' } else { 'gone' }), link $(if ($linked) { 'left' } else { 'gone' })"))
    } elseif ($b.Kind -eq 'eidos') {
      if (-not $b.Hash) { [void]$out.Add(@("${name}: shared save test", 'skip', 'no save for this game')); return }
      if (-not $b.New) { [void]$out.Add(@("${name}: eidos kept the save it was given", $false, 'its slot was empty while it ran')); return }
      $now = Sha $b.File; $old = @(Get-ChildItem $bk -Recurse -File -Filter '*before-*' -ErrorAction SilentlyContinue | Where-Object { (Sha $_.FullName) -eq $b.Hash })
      [void]$out.Add(@("${name}: it was given the shared save", $b.Same, ''))
      [void]$out.Add(@("${name}: what it saved is the shared save now", ($now -eq $b.New), ''))
      [void]$out.Add(@("${name}: the save from before is in the backups", ($old.Count -gt 0), "$($old.Count) found"))
      [IO.File]::WriteAllBytes($b.File, $b.Bytes)
    } elseif ($b.Kind -eq 'pc' -and $b.Files.Count) {
      $copied = @(Get-ChildItem $bk -Recurse -Filter *.rxdata -File -ErrorAction SilentlyContinue | ForEach-Object Name | Select-Object -Unique)
      [void]$out.Add(@("${name}: its saves were backed up before the session", (@($b.Files.Keys | Where-Object { $copied -notcontains $_ }).Count -eq 0), "$($copied.Count) of $($b.Files.Count)"))
      $changed = @($b.Files.Keys | Where-Object { $f = "$($l.Dir)\state\saves\$id\$_"; -not (Test-Path -LiteralPath $f) -or (Sha $f) -ne $b.Files[$_] })
      $stray = @(Get-ChildItem "$($l.Dir)\appdata" -Recurse -Filter *.rxdata -File -ErrorAction SilentlyContinue)
      [void]$out.Add(@("${name}: saves unchanged, and none outside the launcher's folder", ($changed.Count -eq 0 -and $stray.Count -eq 0), "$(if ($changed) { 'changed: ' + ($changed -join ', ') + '; ' })$($stray.Count) in APPDATA"))
    }
  }
  # A window titled with another game's name, and not this one's, is the wrong game.
  $names = @{}; foreach ($gm in (Get-Content (Join-Path $app 'games.json') -Raw -Encoding UTF8 | ConvertFrom-Json)) { $names[$gm.id] = ($gm.title -replace '^Pokemon ', '') }
  # Fulldex 1.7 titles a DS game's window "FullDex", like its game list: started with a .nds, it's the game.
  function DsInFulldex([int]$id) { return [bool]((Get-CimInstance Win32_Process -Filter "ProcessId=$id").CommandLine -match '(?i)\.nds"') }
  function WrongGame([string]$id, [string]$title) {
    $own = $names[$id]; if (-not $own) { return $false }
    if ($title -match ('(?i)\b' + [regex]::Escape($own) + '\b')) { return $false }
    return [bool]($names.Values | Where-Object { $_ -ne $own -and $title -match ('(?i)\b' + [regex]::Escape($_) + '\b') })
  }
  [void]$lanes.Add((NewLane 1))
  while ($todo.Count -or @($lanes | Where-Object { $_.Busy }).Count) {
    foreach ($l in @($lanes | Where-Object { -not $_.Busy })) {
      if ($l.P.HasExited) { $script:lanesGone++; Copy-Item -LiteralPath "$($l.Dir)\test.log" "$Report\play-lane$($l.N)-ended$($script:lanesGone).log" -ErrorAction SilentlyContinue; $fresh = NewLane $l.N; $at = $lanes.IndexOf($l); $lanes[$at] = $fresh; $l = $fresh }
      if (-not (LaneIdle $l)) { continue }
      $row = $todo | Where-Object { $r = $_; -not ($lanes | Where-Object { $_.Busy -and $_.Id -eq $r[0] }) } | Select-Object -First 1
      if (-not $row) { continue }
      $todo.Remove($row); $id = $row[0]; $en = $row[1]; $name = "$id on $en"; $script:played += @($name)
      if ($row[2]) { T play $name 'skip' 'ROM is encrypted: this needs the patch prompt'; continue }
      # 3DS emulators are one engine ("3ds"); the one used is the player's pick.
      if ($en -in 'azahar','azaharplus') { Set-Content "$($l.Dir)\state\engine-$id.txt" '3ds'; Set-Content "$($l.Dir)\state\3ds-emulator.txt" $en } else { Set-Content "$($l.Dir)\state\engine-$id.txt" $en }
      $l.Before = SaveState $l $id $en; $l.Note = ''
      $hand = Spawn "--play $id" $l.Dir; [void]$hand.WaitForExit(20000)
      $l.Busy = $true; $l.Id = $id; $l.En = $en; $l.Name = $name; $l.T = Get-Date; $l.Took = 0; $l.Title = ''; $l.Picture = 0; $l.Steady = $null; $l.Game = $null; $l.Shot = $null; $l.Closing = $null
      $l.Limit = if ($en -in 'gen1','eidos') { 420 } elseif ($en -in 'port','recomp','azahar','azaharplus','pc') { 240 } else { 120 }
    }
    Start-Sleep -Milliseconds 500
    # Each lane's own processes: everything started from its launcher, even after a parent has gone.
    $procs = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
    $born = @{}; foreach ($q in $procs) { $born[[int]$q.ProcessId] = $q.CreationDate }
    foreach ($l in @($lanes | Where-Object { $_.Busy })) {
      # Windows reuses process numbers: a lane forgets processes that have ended, and only takes in a process
      # that started after its parent, so it never adopts another lane's game.
      foreach ($i in @($l.Born.Keys)) { if (-not $born.ContainsKey($i) -or $born[$i] -ne $l.Born[$i]) { $l.Born.Remove($i) } }
      if (-not $l.Born.ContainsKey($l.P.Id) -and $born.ContainsKey($l.P.Id)) { $l.Born[$l.P.Id] = $born[$l.P.Id] }
      do {
        $more = @($procs | Where-Object { $l.Born.ContainsKey([int]$_.ParentProcessId) -and -not $l.Born.ContainsKey([int]$_.ProcessId) -and $_.CreationDate -ge $l.Born[[int]$_.ParentProcessId] })
        foreach ($q in $more) { $l.Born[[int]$q.ProcessId] = $q.CreationDate }
      } while ($more.Count)
      $live = @($l.Born.Keys | ForEach-Object { [int]$_ })
      Lower $live
      ToTestScreen @($live | Where-Object { $_ -ne $l.P.Id }) $l.N
      $png = "$Report\shots\play-$($l.Id)-$($l.En).png"
      if ($l.Closing) {
        # Clean: the game is gone and the launcher is back at its menu, still running.
        $left = @([StableWin]::Windows([int[]]@($live | Where-Object { $_ -ne $l.P.Id })))
        $clean = -not $l.P.HasExited -and $left.Count -eq 0 -and (LaneIdle $l)
        if ($clean -or ((Get-Date) - $l.Closing).TotalSeconds -gt 40) {
          $blind = $env:STABLE_HIDDEN -eq '1' -and $l.Picture -lt 8
          if ($blind) { $l.Title += ' (picture unreadable on the hidden desktop)' }
          $after = New-Object Collections.ArrayList; if ($clean) { AfterChecks $l $after }
          $what = if (-not $clean -and $left.Count) { '; still open: ' + (@($left | ForEach-Object { "'$($_.MainWindowTitle)' " + [StableWin]::Describe($_.MainWindowHandle) }) -join ', ') } else { '' }
          Done $l ($clean -and ($l.Picture -ge 8 -or $blind)) "started in $($l.Took)s, '$($l.Title)'$(if (-not $clean) { if ($l.P.HasExited) { '; the launcher ended' } else { '; the launcher did not come back to its menu after the game closed' } })$what"
          foreach ($x in $after) { T play $x[0] $x[1] $x[2] }
        }
      } elseif ($l.Shot) {
        # An emulator's own menu and status bars are no picture of the game.
        $margin = if ($l.En -in 'azahar','azaharplus') { 15 } else { 0 }
        try { [void][StableWin]::Shot($l.Game.MainWindowHandle, $png); $l.Picture = [StableWin]::Colours($png, $margin) } catch { $l.Picture = 0 }
        # A Vulkan window (the 3DS emulators) can print black: then what the test monitor shows of it.
        if ($l.Picture -lt 8 -and $l.En -in 'azahar','azaharplus','recomp') { try { [void][StableWin]::ScreenShot($l.Game.MainWindowHandle, $png); $l.Picture = [StableWin]::Colours($png, $margin) } catch { } }
        $secs = [int]((Get-Date) - $l.Shot).TotalSeconds
        # Infinite Fusion swallows a close while it still loads (its loaders rescue every exception): a PC game gets 30 s first.
        $settle = if ($l.En -eq 'pc') { 30 } else { 0 }
        if (($l.Picture -ge 8 -and $secs -ge $settle) -or $secs -ge 45) { $l.Title += ", $($l.Picture) colours after ${secs}s"; HurtCopy $l; [void]$l.Game.CloseMainWindow(); $l.Closing = Get-Date }
      } elseif ($l.P.HasExited) {
        Done $l $false "the launcher exited $($l.P.ExitCode) before the game settled"
      } else {
        # (Fulldex's game list, and Gen1Recomp's window while it prepares a game, aren't the game.)
        $game = @([StableWin]::Windows([int[]]@($live | Where-Object { $_ -ne $l.P.Id })) | Where-Object { ($_.MainWindowTitle -notmatch 'Fulldex' -or (DsInFulldex $_.Id)) -and $_.MainWindowTitle -notmatch '^gen1recomp v' }) | Select-Object -First 1
        # An emulator's window is the game once its title names it (before that it is still loading).
        if ($game -and $l.En -in 'azahar','azaharplus' -and $game.MainWindowTitle -notmatch ('(?i)\b' + [regex]::Escape($names[$l.Id]) + '\b')) { $game = $null }
        if ($game) {
          if (-not $l.Steady -or $l.Game.Id -ne $game.Id) { $l.Steady = Get-Date; $l.Game = $game }
          elseif (((Get-Date) - $l.Steady).TotalSeconds -ge 4) {
            # Fulldex titles every DS window "Pokemon SoulSilver" (2026-11-15), and GBA games with an accented path get a
            # plain-named copy: for it, wrong only when the title names another game AND the ROM it got isn't this one's.
            $cmd = (Get-CimInstance Win32_Process -Filter "ProcessId=$($game.Id)").CommandLine
            $wrong = WrongGame $l.Id $game.MainWindowTitle
            if (($wrong -or $game.MainWindowTitle -match 'Fulldex') -and $l.En -eq 'fulldex') {
              $want = (@(Get-Content "$Report\roms.txt" -Encoding UTF8) | Where-Object { $_ -match "^$($l.Id) " } | Select-Object -First 1) -replace '^.*\| fulldex=(.*?) \|.*$', '$1'
              $wrong = -not ($want -and $cmd -like "*$want*")
            }
            if ($wrong) {
              $cl = (Get-CimInstance Win32_Process -Filter "ProcessId=$($game.Id)").CommandLine -replace '"[^"]*\\([^\\"]+)"', '"$1"'
              $par = (Get-CimInstance Win32_Process -Filter "ProcessId=$((Get-CimInstance Win32_Process -Filter "ProcessId=$($game.Id)").ParentProcessId)").CommandLine -replace '"[^"]*\\([^\\"]+)"', '"$1"'
              Done $l $false "the window is another game: '$($game.MainWindowTitle)', started as: $cl; by: $par"; continue
            }
            $l.Took = [int]((Get-Date) - $l.T).TotalSeconds; $l.Title = $game.MainWindowTitle + $(if ($l.Note) { " ($($l.Note))" }); $l.Shot = Get-Date
          }
        } else { $l.Steady = $null; if (UpdateAsked $l) { continue } }
        if (-not $l.Shot -and ((Get-Date) - $l.T).TotalSeconds -gt $l.Limit) {
          $l.P.Refresh(); [void][StableWin]::Shot($l.P.MainWindowHandle, "$Report\shots\failed-$($l.Id)-$($l.En).png")
          $seen = @($live | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue } | ForEach-Object { $t = @([StableWin]::Windows([int[]]@($_.Id)) | ForEach-Object { $_.MainWindowTitle }) -join ' / '; "$($_.ProcessName)='$t'" }) -join ', '
          Done $l $false "no steady game window in $($l.Limit)s; running: $seen$(if ($l.Note) { '; ' + $l.Note })"
        }
      }
    }
  }
  foreach ($l in $lanes) { KillGames $l; try { if (-not $l.P.HasExited) { [void]$l.P.CloseMainWindow(); if (-not $l.P.WaitForExit(15000)) { $l.P.Kill() } } } catch { } }
  # The lanes' page logs stay with the report, to read a failure from.
  foreach ($l in $lanes) { Copy-Item -LiteralPath "$($l.Dir)\test.log" "$Report\play-lane$($l.N).log" -ErrorAction SilentlyContinue }
  ClearGames
  # (Only once Fulldex itself ran: -Engines or -Only may leave it out.)
  if ($SaveFolder -and @($script:played | Where-Object { $_ -match ' on fulldex$' }).Count) {
    $cfg = Join-Path $app 'engines\fulldex\settings.cfg'
    T play 'global options reach the engine: windowed' ((Test-Path $cfg) -and ((Get-Content $cfg) -contains 'fullscreen=0'))
    T play 'global options reach the engine: volume' ((Test-Path $cfg) -and ((Get-Content $cfg) -contains 'volume=0'))
    $gini = Join-Path $app 'engines\gbawide\gba-settings.ini'
    if (@($script:played | Where-Object { $_ -match '^(firered|leafgreen|emerald) on fulldex$' }).Count) { T play 'global options reach the GBA player: volume' ((Test-Path $gini) -and ((Get-Content $gini) -contains 'volume=0')) }
  }
}
# ---------- sync: shared saves across engines. Needs the play stage to have prepared the game. ----------
if (On 'sync') {
  $g = @('firered','leafgreen','emerald') | Where-Object { (Test-Path (Join-Path $saves "$_.sav")) -and ($found -contains $_) } | Select-Object -First 1
  if (-not $g) { T sync 'shared save tests' 'skip' 'needs a FireRed, LeafGreen or Emerald save and ROM' } else {
    $o = "$Work\sync.txt"; $m = Join-Path $saves "$g.sav"; $record = "$st\save-sync\$g.txt"
    # Play runs each game in its own state, so only a sync record in the shared state shows the game is shared there.
    if (-not (Test-Path $record)) {
      Set-Content "$st\engine-$g.txt" 'gen1'
      $q = NoConsole "--play $g"; $w = Get-Date; $shown = $null
      try { $q.PriorityClass = $Priority } catch { }
      while (((Get-Date) - $w).TotalSeconds -lt 420 -and -not $q.HasExited -and -not $shown) { Start-Sleep 1; $gp = @(GameProcs | ForEach-Object { $_.Id }); Lower $gp; ToTestScreen $gp 0; $shown = @([StableWin]::Windows([int[]]$gp)) | Select-Object -First 1 }
      T sync "${g}: prepared for Gen1Recomp" ([bool]$shown)
      Start-Sleep 5; if ($shown) { [void]$shown.CloseMainWindow() }; if (-not $q.WaitForExit(40000)) { $script:prepKilled = $true; try { $q.Kill() } catch { } }; ClearGames
    }
    # A fresh result each time: a run that is killed or writes nothing must not read as the last run's answer.
    # Each run's test events too, so the checks below can see what it did in which order.
    $ev = "$Work\sync-events.jsonl"; $env:NATIVEMONS_TEST_EVENTS = $ev; $script:syncRuns = @()
    function Sync1 {
      Remove-Item $o, $ev -ErrorAction SilentlyContinue; $code = Launcher @('--sync',$g,$o) 180
      $word = if ($code -eq -999) { 'timeout' } elseif (-not (Test-Path $o)) { "no result (exit $code)" } else { ((Get-Content $o -Raw) -split "`n" | Select-Object -First 1).Trim() }
      $script:syncRuns += ,[pscustomobject]@{ Result = $word; Events = @(Read-Events $ev) }
      $word
    }
    $one = Sync1
    T sync "${g}: first sync completes" ($one -in 'level','changed') "$one"
    # A sync that wrote no events never looked at the saves. Record why, so a skipped sync explains itself.
    if (-not $script:syncRuns[-1].Events.Count) {
      $gd = "$st\gen1recomp"; $diag = "$Report\sync-diag.txt"
      $psi = New-Object Diagnostics.ProcessStartInfo "$app\love\love.exe", "`"$app\engines\gen1recomp`""; $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = "$app\engines\gen1recomp"; $psi.RedirectStandardOutput = $true
      foreach ($kv in @{ NATIVEMONS_CLI = 'games'; POKEPORT_IDENTITY = 'nativemons-portable'; NATIVEMONS_DATA_DIR = $gd; POKEPORT_NO_DISCORD = '1' }.GetEnumerator()) { $psi.EnvironmentVariables[$kv.Key] = $kv.Value }
      $gp = [Diagnostics.Process]::Start($psi); $rows = $gp.StandardOutput.ReadToEnd(); [void]$gp.WaitForExit(60000)
      $row = @($rows -split "`n" | Where-Object { $_ -match "^$g`t" }) | Select-Object -First 1
      $lines = @("time $(Get-Date -Format 'HH:mm:ss')", "setup launcher killed: $([bool]$script:prepKilled)", "games row: $row", "marker: $(Test-Path "$gd\$g\rom-cache.complete")",
        "data folder: $(Test-Path $gd); part folder: $(Test-Path "$gd.part")", "runs: $((Get-ChildItem "$st\runs", "$st\gb-runs" -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', ')",
        "still running: $((@(GameProcs) | ForEach-Object { "$($_.ProcessName) $($_.Id)" }) -join ', ')", "files:") + @(Get-ChildItem "$gd\$g" -Force -ErrorAction SilentlyContinue | ForEach-Object { "  $($_.Name) $($_.LastWriteTime.ToString('HH:mm:ss'))" })
      Set-Content $diag $lines
      T sync "${g}: the first sync looked at the saves (it wrote its events)" $false ("skipped; " + (($lines[1..4]) -join '; '))
    }
    # Without this, a game that isn't sharing at all would pass every check below.
    T sync "${g}: its save really is shared between the engines" (Test-Path $record) $(if (-not (Test-Path $record)) { 'no sync record: the checks below would prove nothing' })
    $two = Sync1
    T sync "${g}: nothing changed, so a second sync does nothing" ($two -eq 'level') "$two"
    $goodCopy = "$Work\good.sav"; Copy-Item $m $goodCopy
    $record = "$st\save-sync\$g.txt"
    function Hurt([int]$from, [int]$to) { $bytes = [IO.File]::ReadAllBytes($m); for ($sector = $from; $sector -lt $to; $sector += 0x1000) { for ($i = $sector + 0x100; $i -lt $sector + 0x300; $i++) { $bytes[$i] = $bytes[$i] -bxor 0x5A } }; [IO.File]::WriteAllBytes($m, $bytes) }
    # Both of a GBA save's copies ruined: nothing in it can be trusted, and the other engine's save must stay as it was.
    $gen1Before = (Get-Content $record -ErrorAction SilentlyContinue | Where-Object { $_ -match '^gen1=' })
    $recordBefore = Get-Content $record -Raw -ErrorAction SilentlyContinue
    Hurt 0 0x1C000
    $badCheck = (Bridge check $m).Code
    T sync "${g}: a ruined save is seen as damaged" ($badCheck -ne 0) "check $badCheck"
    $three = Sync1
    $recordAfter = Get-Content $record -Raw -ErrorAction SilentlyContinue
    T sync "${g}: a ruined save isn't spread to the other engine" ($three -in 'kept','conflict' -and $recordBefore -eq $recordAfter) "$three; record $(if ($recordBefore -eq $recordAfter) { 'unchanged' } else { 'CHANGED' })"
    $threeEvents = $script:syncRuns[-1].Events
    if ($three -ne 'kept') { T sync "${g}: events: the ruined save failed its check, then the sync kept both" 'skip' "sync said $three" }
    elseif (-not $threeEvents.Count) { T sync "${g}: events: the ruined save failed its check, then the sync kept both" 'skip' 'this launcher writes no test events' }
    else {
      $miss = Find-EventOrder $threeEvents @('job_start job=sync', 'save_check ok=false', 'job_end job=sync result=kept')
      $sharedBad = @($threeEvents | Where-Object { $_.event -eq 'job_end' -and $_.result -eq 'changed' }).Count
      T sync "${g}: events: the ruined save failed its check, then the sync kept both" (-not $miss -and -not $sharedBad) $(if ($miss) { "missing: $miss" })
    }
    Copy-Item $goodCopy $m -Force
    $four = Sync1
    T sync "${g}: with the save restored, sync is level" ($four -eq 'level') "$four"
    # One copy ruined: the game itself would load the other, and the launcher may too, as long as what it shares is sound.
    Hurt 0 0xE000
    $oneCheck = (Bridge check $m).Code; $five = Sync1
    T sync "${g}: one copy ruined: it's kept back, or the sound copy is used" (($five -in 'kept','conflict') -or ($oneCheck -eq 0 -and $five -in 'changed','level')) "check $oneCheck, $five"
    Copy-Item $goodCopy $m -Force
    $six = Sync1; $seven = Sync1
    T sync "${g}: restored again, it settles" ($seven -eq 'level') "$six then $seven"
    # A small patch of damage. A save that fails its checks must never go across: only one that still reads sound may.
    $bytes = [IO.File]::ReadAllBytes($m); for ($i = 0x100; $i -lt 0x1100; $i++) { $bytes[$i] = $bytes[$i] -bxor 0x5A }; [IO.File]::WriteAllBytes($m, $bytes)
    $smallCheck = (Bridge check $m).Code; $same = (Bridge compare $goodCopy $m).Code; $eight = Sync1
    T sync "${g}: small damage: nothing unsound is shared" (($eight -in 'kept','conflict','level') -or ($smallCheck -eq 0 -and $eight -eq 'changed')) "check $smallCheck, same as good copy: $($same -eq 0), sync $eight"
    Copy-Item $goodCopy $m -Force; [void](Sync1); $nine = Sync1
    T sync "${g}: restored after that too, it settles" ($nine -eq 'level') "$nine"
    $bk = @(Get-ChildItem "$st\save-backups" -Recurse -File -ErrorAction SilentlyContinue).Count
    T sync 'backups were kept along the way' ($bk -gt 0) "$bk files"
    # In the event log, every sync that changed a save checked it and backed it up before it ended.
    $changedRuns = @($script:syncRuns | Where-Object { $_.Result -eq 'changed' })
    if (-not @($script:syncRuns | Where-Object { $_.Events.Count }).Count) { T sync 'events: check, then backup, before every change' 'skip' 'this launcher writes no test events' }
    elseif (-not $changedRuns.Count) { T sync 'events: check, then backup, before every change' 'skip' 'no sync changed a save' }
    else {
      $bad = @($changedRuns | ForEach-Object { Find-EventOrder $_.Events @('job_start job=sync', 'save_check ok=true', 'backup', 'job_end job=sync result=changed') } | Where-Object { $_ })
      T sync 'events: check, then backup, before every change' (-not $bad.Count) "$($changedRuns.Count) changing syncs$(if ($bad) { "; missing: $($bad -join ', ')" })"
    }
  }
  Remove-Item env:NATIVEMONS_TEST_EVENTS -ErrorAction SilentlyContinue
}
# ---------- window: real key presses through the real window ----------
if (On 'window') {
  ClearGames
  $pagesLog = "$Work\pages.log"; $env:NATIVEMONS_TEST_LOG = $pagesLog
  # The log also carries other lines (quick-start, morph): the page is the last "depth|title" line.
  # The launcher logs a page when it draws it: ask it to draw first. Before the first page there is no log yet.
  function Now { if ($h) { [void][StableWin]::RedrawWindow($h, [IntPtr]::Zero, [IntPtr]::Zero, 0x181) }; Get-Content -LiteralPath $pagesLog -ErrorAction SilentlyContinue | Where-Object { $_ -match '^\d+\|' } | Select-Object -Last 1 }
  $p = NoConsole ''
  $t = Get-Date; do { Start-Sleep -Milliseconds 400; $lw = @([StableWin]::Windows([int[]]@($p.Id))) | Select-Object -First 1 } while (-not $lw -and ((Get-Date) - $t).TotalSeconds -lt 120); $h = if ($lw) { $lw.MainWindowHandle } else { [IntPtr]::Zero }
  $w = Get-Date; do { Start-Sleep -Milliseconds 250 } while ("$(Now)" -notmatch '^1\|nativeMons' -and ((Get-Date) - $w).TotalSeconds -lt 300); Start-Sleep 2
  $U=0x26;$D=0x28;$L=0x25;$R=0x27;$E=0x0D;$B=0x1B
  function Alive { $p.Refresh(); (-not $p.HasExited) -and $p.Responding }
  function WaitPage([string]$rx, [int]$secs = 30) { $w = Get-Date; do { if ((Now) -match $rx) { return $true }; Start-Sleep -Milliseconds 250 } while (((Get-Date) - $w).TotalSeconds -lt $secs); return $false }
  # The launcher ignores keys while it's busy, so each step waits to see the screen it expects, by name.
  # Once a step lands on the wrong screen every later key is off too: skip the rest rather than wait out each one.
  $script:lost = $false
  function Visit([string]$name, [string]$rx, [int]$depth) {
    if ($script:lost) { T window "opens $name" 'skip' 'an earlier step went wrong'; return }
    [StableWin]::Key($h,$E)
    $ok = WaitPage "^$depth\|$rx" 10
    [void][StableWin]::Shot($h, "$Report\shots\win-$($name -replace ' ','-').png")
    $alive = Alive; T window "opens $name" ($ok -and $alive) "$(Now)$(if (-not $alive) { '; not responding, exited: ' + $p.HasExited })"
    if (-not ($ok -and $alive)) { $script:lost = $true; return }
    $n = 0; do { [StableWin]::Key($h,$B); $back = WaitPage "^$($depth - 1)\|" 6; $n++ } while (-not $back -and $n -lt 4)
    if (-not $back) { T window "back from $name" $false "$(Now)" }
  }
  $atHome = (Alive) -and (WaitPage '^1\|nativeMons' 10)
  T window 'starts on the home screen' $atHome "$(Now); exited $($p.HasExited), responding $($p.Responding), window $h"
  if ($atHome) {
    [StableWin]::Key($h,$D); Visit 'Games' 'Games$' 2
    [StableWin]::Key($h,$R); Visit 'Collection' 'Pokedex$' 2
    [StableWin]::Key($h,$R); Visit 'Mods' 'Mods' 2
    [StableWin]::Key($h,$R); Visit 'ROMs' 'ROM folders$' 2
    # The home screen's second row: Emu, Move, Settings, Exit.
    1..3 | ForEach-Object { [StableWin]::Key($h,$L) }; [StableWin]::Key($h,$D); Visit 'Emu' 'Emulators$' 2
    if (-not $script:lost) { [StableWin]::Key($h,$R); Visit 'Move' 'Move Pokemon' 2 }
    if (-not $script:lost) { [StableWin]::Key($h,$R); [StableWin]::Key($h,$E); $set = WaitPage '^2\|Settings$'; T window 'opens Settings' $set "$(Now)"; if (-not $set) { $script:lost = $true } }
    else { T window 'opens Settings' 'skip' 'an earlier step went wrong' }
    # Every row but the ones that download, open a file dialog or flip a setting (3DS games, Ask to share Zakuro findings,
    # 3DS build speed, Quick start, Discord).
    $rows = @(@('Fulldex settings','Fulldex$'), @('Gen1Recomp settings','Gen1Recomp$'), $null, $null, $null, $null, @('Export saves','Export saves'), $null, @('Game options','Game options$'), @('Wallpapers','Wallpapers$'), @('Controls','Controls$'), @('Screenshots','Screenshots$'), $null, $null, @('Updates','Updates$'), @('Credits','Credits$'), @('Last session','Last session$'))
    # Wide layout has a row only on a screen that fits it (the launcher's WideFits).
    $wa = [Windows.Forms.Screen]::FromHandle([IntPtr]$h).WorkingArea
    if ($wa.Width -ge 1000 -and $wa.Width -gt $wa.Height * 1.2) { $rows = $rows[0..11] + @($null) + $rows[12..($rows.Count - 1)] }
    # The Rust launcher has a Light mode row after Quick start (it logs each page's rows; the C# doesn't).
    if (Select-String -LiteralPath $pagesLog -SimpleMatch 'Light mode:' -Quiet) { $rows = $rows[0..11] + @($null) + $rows[12..($rows.Count - 1)] }
    # The Rust launcher logs each page's rows: there each row is found by name, so new rows can't shift the walk.
    $logged = @(Select-String -LiteralPath $pagesLog -Pattern '^\d+ items 0: Fulldex \| ' -ErrorAction SilentlyContinue) | Select-Object -Last 1
    if ($logged) {
      $visit = @{ 'Fulldex' = @('Fulldex settings','Fulldex$'); 'Gen1Recomp' = @('Gen1Recomp settings','Gen1Recomp$'); 'Export saves' = @('Export saves','Export saves'); 'Game options' = @('Game options','Game options$'); 'Wallpapers' = @('Wallpapers','Wallpapers$'); 'Controls' = @('Controls','Controls$'); 'Screenshots' = @('Screenshots','Screenshots$'); 'Updates' = @('Updates','Updates$'); 'Credits' = @('Credits','Credits$'); 'Last session' = @('Last session','Last session$') }
      $names = @(($logged.Line -replace '^\d+ items ', '') -split ' \| ' | ForEach-Object { ($_ -replace '^\d+: ', '') -replace ':.*$', '' })
      $rows = @($names | ForEach-Object { if ($visit.ContainsKey($_)) { ,$visit[$_] } else { $null } })
      $missing = @($visit.Keys | Where-Object { $names -notcontains $_ })
      if ($missing.Count) { T window 'Settings has every row it should' $false "missing: $($missing -join ', ')"; $script:lost = $true }
    }
    # Once a step has gone wrong, no more keys: a press on the wrong screen could start a game.
    for ($i = 0; $i -lt $rows.Count -and -not $script:lost; $i++) { if ($rows[$i]) { Visit $rows[$i][0] $rows[$i][1] 3 }; if ($i -lt $rows.Count - 1 -and -not $script:lost) { [StableWin]::Key($h,$D) } }
    [StableWin]::Key($h,$B); T window 'back on the home screen' (WaitPage '^1\|nativeMons' 10) "$(Now)"
  }
  # Change a ROM version through its page, if a game has two: opened straight with --game, so no counting down the list.
  $idx = [array]::IndexOf($found, 'platinum')
  $two = @($romLines | Where-Object { $_ -match '^platinum found=([2-9])' }).Count -gt 0
  $pick = "$st\rom-platinum.txt"
  if ($two -and $idx -ge 0 -and (Alive)) {
    [void]$p.CloseMainWindow(); [void]$p.WaitForExit(8000)
    $p = NoConsole '--game platinum --launcher'
    Copy-Item -LiteralPath $pagesLog (Join-Path $Report 'window-pages.log') -ErrorAction SilentlyContinue; Remove-Item $pagesLog -ErrorAction SilentlyContinue
    $t = Get-Date; do { Start-Sleep -Milliseconds 400; $lw = @([StableWin]::Windows([int[]]@($p.Id))) | Select-Object -First 1 } while (-not $lw -and ((Get-Date) - $t).TotalSeconds -lt 120); $h = if ($lw) { $lw.MainWindowHandle } else { [IntPtr]::Zero }
    [void](WaitPage 'Platinum$' 300); Start-Sleep 1
    $before = Get-Content $pick
    [void][StableWin]::Shot($h,"$Report\shots\win-gamepage.png")
    # Play, Engine, then Randomize on a game that can be randomized, then ROM version.
    $downs = if (Select-String -LiteralPath $pagesLog -SimpleMatch 'Randomize' -Quiet) { 3 } else { 2 }
    1..$downs | ForEach-Object { [StableWin]::Key($h,$D) }
    # The picker may open on the dump in use, or with nothing highlighted: try moving down one, two, then up.
    $moves = @(@(), @($D), @($D,$D), @($U)); $off = ''
    for ($k = 0; $k -lt $moves.Count; $k++) {
      [StableWin]::Key($h,$E)
      # A key lost (someone moved the window) lands on another row: stop there rather than press on into it.
      if (-not (WaitPage 'ROM version' 6)) { $after = $before; $off = " (off course on $(Now): was the window moved?)"; break }
      foreach ($m in $moves[$k]) { [StableWin]::Key($h,$m) }
      [void][StableWin]::Shot($h,"$Report\shots\win-picker.png"); [StableWin]::Key($h,$E); Start-Sleep 10
      $after = Get-Content $pick
      if ($after -ne $before) { break }
    }
    T window 'ROM version: choosing another saves it' ($after -ne $before) "$($before.Substring(0,8)) to $($after.Substring(0,8))$off"
    [void][StableWin]::Shot($h,"$Report\shots\win-after-version.png")
    T window 'ROM version: still running afterwards' (Alive)
  } else { T window 'ROM version' 'skip' 'needs two Platinum dumps' }
  # No more key presses here: Play would be the selected row.
  $games = @(GameProcs)
  T window 'nothing was started by accident' ($games.Count -eq 0) (($games | ForEach-Object ProcessName) -join ',')
  ClearGames
  if (-not $p.HasExited) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(8000)) { T window 'closes cleanly' $false; $p.Kill() } else { T window 'closes cleanly' $true } }
  if (Test-Path -LiteralPath $pagesLog) { Copy-Item -LiteralPath $pagesLog (Join-Path $Report 'window-pages.log') -Force }
}
# ---------- updater: a fake old install, updated from local releases on both channels ----------
if (On 'updater') {
  ClearGames
  $env:NATIVEMONS_STATE = $null; Remove-Item env:NATIVEMONS_STATE -ErrorAction SilentlyContinue
  $old = "$Work\old"; $rel = "$Work\releases"
  New-Item -ItemType Directory -Force "$rel\stable","$rel\bleeding-edge" | Out-Null
  $tag = Split-Path $Package -Leaf
  Copy-Item -LiteralPath $Package "$rel\stable\$tag"; Copy-Item -LiteralPath $Package "$rel\bleeding-edge\$tag"
  $sha = (Get-FileHash -LiteralPath $Package -Algorithm SHA256).Hash.ToLower()
  function Rel([string]$c, [int]$b, [string]$r, [string]$s = $sha) { Set-Content "$rel\$c\release.json" (@{ channel = $c; build = $b; revision = $r; package = $tag; sha256 = $s } | ConvertTo-Json) -Encoding Ascii }
  $env:NATIVEMONS_UPDATE_URL = 'file:///' + ($rel -replace '\\','/') + '/'
  New-Item -ItemType Directory -Force "$old\state\save-backups","$old\engines\fulldex\saves","$old\engines\fulldex\roms","$old\engines\nativeplat\userdata\saves\diamond","$old\engines\eidos\userdata\profiles\black\saves","$old\engines\gen1recomp\src\old","$old\engines\pokeplatinum" | Out-Null
  $mine = @{ 'state\rom-folders.txt'='I:\none'; 'state\save-backups\keep.sav'='backup'; 'engines\fulldex\saves\platinum.sav'='SAVE'; 'engines\fulldex\roms\x.gba'='ROMCOPY'; 'engines\fulldex\settings.cfg'='volume=33'; 'engines\nativeplat\userdata\saves\diamond\nativemons.sav'='NPSAVE'; 'engines\nativeplat\userdata\options.ini'='volume = 7'; 'engines\eidos\userdata\profiles\black\saves\pokeblack.sav'='EIDOSSAVE'; 'engines\pokeplatinum\save.bin'='PORTSAVE' }
  foreach ($k in $mine.Keys) { Set-Content "$old\$k" $mine[$k] -NoNewline }
  Set-Content "$old\engines\gen1recomp\src\old\stale.lua" 'stale'; Set-Content "$old\games.json" '[]'
  $oexe = "$old\NativeMonsLauncher.exe"
  function Ver([string]$c, [int]$b, [string]$r) { Set-Content "$old\version.txt" "channel=$c`nbuild=$b`nrevision=$r" -Encoding Ascii }
  # The copy retries: a virus scan of the exe just run can hold it for a moment.
  function Up { $w = [Diagnostics.Stopwatch]::StartNew(); while ($true) { try { Copy-Item -LiteralPath $exe $oexe -Force -ErrorAction Stop; break } catch { if ($w.Elapsed.TotalSeconds -gt 10) { throw }; Start-Sleep -Milliseconds 250 } }; Remove-Item "$oexe.old","$Work\u.txt" -ErrorAction SilentlyContinue; $q = Start-Process $oexe -ArgumentList "--update `"$Work\u.txt`"" -PassThru -WindowStyle Hidden; if (-not $q.WaitForExit(540000)) { $q.Kill(); return 'TIMED OUT' }; (Get-Content "$Work\u.txt" -ErrorAction SilentlyContinue) -join ' | ' }
  function Channel { ((Get-Content "$old\version.txt") -join ' ') }

  Ver 'bleeding-edge' 1 'aaaa'; Rel 'bleeding-edge' 100 'bbbb'
  $r = Up; T updater 'dev: a newer build is applied' ($r -match 'ready True' -and $r -match 'result ok' -and (Channel) -match 'channel=bleeding-edge build=100') "$r"
  $kept = @($mine.Keys | Where-Object { (Get-Content "$old\$_" -Raw) -ne $mine[$_] })
  T updater 'saves, ROM copies, settings and state are kept' ($kept.Count -eq 0) ($kept -join ', ')
  foreach ($f in 'engines\fulldex\Pokemon Fulldex.exe','engines\nativeplat\nativeplat.exe','engines\gen1recomp\main.lua','love\lovec.exe','tools\mon-bridge\mon-bridge.exe') { T updater "installs $f" (Test-Path "$old\$f") }
  T updater 'files gone from the release are removed' (-not (Test-Path "$old\engines\gen1recomp\src\old\stale.lua"))
  T updater 'its work folder is cleaned up' (-not (Test-Path "$old\state\update"))
  T updater 'games.json came from the release' ((Get-Item "$old\games.json").Length -gt 100)
  $r = Up; T updater 'dev: same build, nothing to do' ($r -match 'ready False' -and (Channel) -match 'build=100') "$r"

  Ver 'bleeding-edge' 100 'bbbb'; Rel 'stable' 5 'cccc'; Set-Content "$old\state\update-channel.txt" 'stable'
  $r = Up; T updater 'switch to Stable works though its build number is lower' ($r -match 'ready True' -and (Channel) -match 'channel=stable build=5') "$r"
  $kept = @($mine.Keys | Where-Object { (Get-Content "$old\$_" -Raw) -ne $mine[$_] })
  T updater 'still kept after switching channel' ($kept.Count -eq 0) ($kept -join ', ')
  $r = Up; T updater 'Stable: up to date afterwards' ($r -match 'ready False') "$r"
  if ($Full) { Rel 'stable' 6 'dddd'; $r = Up; T updater 'Stable: a newer stable build is applied' ($r -match 'ready True' -and (Channel) -match 'build=6') "$r" } else { Ver 'stable' 6 'dddd' }
  Set-Content "$old\state\update-channel.txt" 'bleeding-edge'; Rel 'bleeding-edge' 100 'dddd'
  $r = Up; T updater 'switch back to Dev at the same commit: nothing to download' ($r -match 'ready False') "$r"
  Set-Content "$old\state\update-channel.txt" 'stable'
  Rel 'stable' 7 'eeee' ('0' * 64); $before = Channel
  $r = Up; T updater 'a download failing its hash changes nothing' ($r -notmatch 'result ok' -and (Channel) -eq $before) "$r"
  $kept = @($mine.Keys | Where-Object { (Get-Content "$old\$_" -Raw) -ne $mine[$_] })
  T updater 'still kept after the failed update' ($kept.Count -eq 0) ($kept -join ', ')
  Remove-Item "$rel\stable\release.json"
  $r = Up; T updater 'no release to read: reports it, changes nothing' ($r -notmatch 'result ok' -and (Channel) -eq $before) "$r"
  Remove-Item env:NATIVEMONS_UPDATE_URL -ErrorAction SilentlyContinue
}
# ---------- nothing of the player's changed ----------
$env:APPDATA = $oldAppData
T integrity 'ROM folder is exactly as it was' ((($romsBefore) -join "`n") -eq ((RomList) -join "`n")) "$(@($romsBefore).Count) ROMs"
foreach ($k in $saveHashes.Keys) { if ($saveHashes[$k] -ne (Sha $k)) { T integrity "source save changed: $k" $false } }
if ($saveHashes.Count) { T integrity 'source saves are exactly as they were' $true "$($saveHashes.Count) saves" }
$left = @(GameProcs); T integrity 'no game left running' ($left.Count -eq 0) (($left | ForEach-Object ProcessName) -join ',')
} catch {
  # A suite that stopped early has not passed anything.
  # What it finished doesn't make the group it stopped in a pass, or -Retest would leave it out.
  if ($script:lastGroup -and $script:lastGroup -ne 'suite') { T $script:lastGroup 'stopped before finishing' $false }
  T suite 'ran to the end' $false "$($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber)"
} finally {
  if ($keeper) { Stop-Job $keeper -ErrorAction SilentlyContinue; Remove-Job $keeper -Force -ErrorAction SilentlyContinue }
  $env:APPDATA = $oldAppData; Remove-Item env:NATIVEMONS_STATE, env:NATIVEMONS_UPDATE_URL, env:NATIVEMONS_TEST_LOG, env:NATIVEMONS_TEST_QUIET, env:SDL_AUDIODRIVER, env:SDL_AUDIO_DRIVER, env:ALSOFT_DRIVERS -ErrorAction SilentlyContinue
  try { ClearGames; foreach ($p in Get-Process NativeMonsLauncher -ErrorAction SilentlyContinue) { if ($p.Path -and $p.Path.StartsWith($Work, [StringComparison]::OrdinalIgnoreCase)) { $p.Kill() } } } catch { }
}
# The verdict covers every group's latest result, not only this run's.
$lines = @(foreach ($g in $AllGroups + 'suite' + 'integrity') { if (Test-Path (GroupFile $g)) { Get-Content (GroupFile $g) | ForEach-Object { $f = $_ -split "`t", 3; '{0,-4} {1,-10} {2}{3}' -f $f[0], $g, $f[1], $(if ($f[2]) { "  [$($f[2])]" }) } } })
$pass = @($lines | Where-Object { $_ -like 'PASS*' }).Count; $fail = @($lines | Where-Object { $_ -like 'FAIL*' }).Count; $skipped = @($lines | Where-Object { $_ -like 'SKIP*' }).Count
$notRun = @($AllGroups | Where-Object { (GroupState $_) -eq 'NOT RUN' })
$failedGroups = @($AllGroups + 'suite' + 'integrity' | Where-Object { (GroupState $_) -eq 'FAILED' })
$manual = @(
  'Play a real save in Fulldex, then Gen1Recomp, and back, checking story progress and map position',
  'A controller through every screen', 'New save and import name dialogs, and the file dialogs',
  'Encrypted ROM: the patch prompt at import', 'Mod zip install', 'Open in PKHeX and OpenHome, then Bring back',
  'A romhack played, saved and resumed through the launcher', 'Restore an exported save on a real 3DS')
$end = @('', 'Groups:') + (Overview | ForEach-Object { "  $_" }) + @('', "PASS $pass  FAIL $fail  SKIP $skipped", 'Needs a person, not covered above:') + ($manual | ForEach-Object { "  - $_" })
if ($LauncherOverride) { $end += 'The launcher was overridden: run again on the published package before releasing.' }
$ready = $fail -eq 0 -and $pass -gt 0 -and $notRun.Count -eq 0
$quickGroups = @('play','snapshots','updater' | Where-Object { Test-Path "$(GroupFile $_).quick" })
if ($failedGroups) { $end += "Retest with -Retest, which runs: $(@($failedGroups + $notRun | Select-Object -Unique) -join ' ')" }
$end += $(if ($ready -and $quickGroups) { "VERDICT: no automated failures, $skipped skipped, in a quick run of $($quickGroups -join ' '). A release needs those with -Full." } elseif ($ready -and $LauncherOverride) { "VERDICT: no automated failures, $skipped skipped, on a local launcher. Not a release decision." } elseif ($ready) { "VERDICT: no automated failures, $skipped skipped." } elseif ($fail -eq 0 -and $notRun.Count) { "VERDICT: NOT READY. Not run yet: $($notRun -join ' ')" } else { 'VERDICT: NOT READY.' })
Set-Content $log (@($header) + $lines + $end)
$end | ForEach-Object { Write-Output $_ }
if (-not $Keep) { Remove-Item $Work -Recurse -Force -ErrorAction SilentlyContinue }
exit $(if ($ready) { 0 } else { 1 })
