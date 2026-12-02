# Drops the hints in the shared lists (the nativemons-hints branch) that 3dsrecomp's own analysis already finds, so
# each list holds only places a build still needs. Run it after merging and after every Zakuro pin update.
#   prune.ps1 -Branch <checkout of the nativemons-hints branch> -Roms <folder of your 3DS dumps> [-Only <code>]
#             [-Tool <nativemons-recomp.exe>] [-Commit]
# Without -Tool it uses the nativemons-recomp of the Zakuro release launcher\build-all.ps1 pins. It reads only each
# dump's code, from a small code-only copy in a temp folder; your dumps are never changed. -Commit commits, never pushes.
param([Parameter(Mandatory)][string]$Branch, [Parameter(Mandatory)][string]$Roms, [string]$Only, [string]$Tool, [switch]$Commit)
$ErrorActionPreference = 'Stop'
if ((git -C $Branch rev-parse --abbrev-ref HEAD) -ne 'nativemons-hints') { throw "$Branch isn't on the nativemons-hints branch." }
$work = Join-Path ([IO.Path]::GetTempPath()) "nativemons-prune-$PID"
New-Item -ItemType Directory -Force $work | Out-Null

# The dump's executable partition with its header saying "not encrypted" and no RomFS: the header, the exheader and
# the ExeFS, a few MB. False when it isn't a cartridge dump or executable.
function Save-Code([string]$rom, [string]$to) {
    $f = [IO.File]::OpenRead($rom)
    try {
        $read = { param($at, $n) $b = New-Object byte[] $n; $f.Position = $at; $got = 0
            while ($got -lt $n) { $r = $f.Read($b, $got, $n - $got); if ($r -le 0) { break }; $got += $r }
            if ($got -lt $n) { $null } else { , $b } }
        $start = & $read 0 0x200
        if (-not $start) { return $false }
        $magic = [Text.Encoding]::ASCII.GetString($start, 0x100, 4)
        $ncch = if ($magic -eq 'NCSD') { [int64][BitConverter]::ToUInt32($start, 0x120) * 0x200 } elseif ($magic -eq 'NCCH') { 0 } else { return $false }
        $h = & $read $ncch 0x200
        if (-not $h -or [Text.Encoding]::ASCII.GetString($h, 0x100, 4) -ne 'NCCH') { return $false }
        $end = ([int64][BitConverter]::ToUInt32($h, 0x1A0) + [BitConverter]::ToUInt32($h, 0x1A4)) * 0x200
        if ($end -le 0x200 -or $end -gt 64MB) { return $false }
        $body = & $read $ncch $end
        if (-not $body) { return $false }
        # As GodMode9 marks a decrypted dump: crypto method 0, NoCrypto on, fixed key and seed off. RomFS size 0.
        $body[0x18B] = 0
        $body[0x18F] = ($body[0x18F] -bor 0x04) -band (-bnot 0x21) -band 0xFF
        for ($i = 0x1B0; $i -lt 0x1B8; $i++) { $body[$i] = 0 }
        [IO.File]::WriteAllBytes($to, $body)
        return $true
    } finally { $f.Dispose() }
}

try {
    $made = "a local nativemons-recomp ($Tool)"
    if (-not $Tool) {
        $pin = [regex]::Match((Get-Content -Raw (Join-Path $PSScriptRoot '..\..\launcher\build-all.ps1')), "zakuroRelease = '([^']+)'").Groups[1].Value
        if (-not $pin) { throw 'No Zakuro pin found in launcher\build-all.ps1.' }
        gh release download $pin -R Hailey-Ross/zakuro -p 'zakuro-nativemons-windows-x64.zip' -D $work
        Expand-Archive (Join-Path $work 'zakuro-nativemons-windows-x64.zip') (Join-Path $work 'zakuro')
        $Tool = Join-Path $work 'zakuro\zakuro\nativemons-recomp.exe'
        $made = "Zakuro $pin"
    }
    if ((& $Tool 2>&1 | Out-String) -notmatch 'prune') { throw "The nativemons-recomp of $made has no prune command." }

    # Which dump holds which code (<title id>-<code hash>, as the lists are named).
    $codes = @{}
    foreach ($rom in Get-ChildItem -LiteralPath $Roms -Recurse -File -Include *.3ds, *.cci, *.cxi) {
        $cxi = Join-Path $work "code$($codes.Count).cxi"
        if (-not (Save-Code $rom.FullName $cxi)) { continue }
        $m = [regex]::Match((& $Tool id $cxi 2>&1 | Out-String), 'id ([0-9A-F]{16}) ([0-9A-F]{16})')
        $code = "$($m.Groups[1].Value)-$($m.Groups[2].Value)"
        if ($m.Success -and -not $codes.ContainsKey($code)) { $codes[$code] = $cxi } else { Remove-Item -LiteralPath $cxi }
    }

    $dir = Join-Path $Branch 'hints'
    foreach ($file in Get-ChildItem $dir -Filter *.hints | Sort-Object Name) {
        $code = $file.BaseName
        if ($Only -and $code -ne $Only) { continue }
        if (-not $codes.ContainsKey($code)) { "${code}: no dump of this code in $Roms, left as it is."; continue }
        $out = Join-Path $work "$code.hints"
        $said = & $Tool prune $codes[$code] $file.FullName $out 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $out)) { throw "Pruning $code failed: $said" }
        $before = @(Get-Content -LiteralPath $file.FullName | Where-Object { $_ -match '^[0-9A-F]{8}$' }).Count
        $after = @(Get-Content -LiteralPath $out | Where-Object { $_ -match '^[0-9A-F]{8}$' }).Count
        # Unchanged lists keep their bytes: a changed checksum makes every player's launcher rebuild that game.
        if ($after -lt $before) { Copy-Item -LiteralPath $out $file.FullName -Force }
        "${code}: $before -> $after hints"
    }

    # LF only: index.txt checksums the exact bytes the launcher downloads.
    $index = Get-ChildItem $dir -Filter *.hints | Sort-Object Name | ForEach-Object { "$($_.Name) $((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())`n" }
    [IO.File]::WriteAllText((Join-Path $Branch 'index.txt'), ($index -join ''))
    if ($Commit -and (git -C $Branch status --porcelain)) {
        git -C $Branch add hints index.txt
        git -C $Branch commit -q -m "Pruned against $made" -m 'Only places 3dsrecomp does not find by itself stay.'
        "Committed, not pushed: git -C `"$Branch`" push origin nativemons-hints"
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
