# Drift check for the Pokedex tables: Gen 1 against pret/pokered and Gen 2 against pret/pokecrystal, as the launcher
# reads the tables (dex_data.rs: typing in that generation, the newest evolution rules that game's group had).
# Checks dex order (by name), types and evolutions, and prints every mismatch. pret stays a reference: its plain-text
# data is downloaded from raw.githubusercontent.com into the cache folder (a temp folder when none is given, deleted
# after), never into the repo. Run through build.ps1 -VerifyAgainstPret. Exit code 1 when anything differs.
param([Parameter(Mandatory)][string]$Data, [Parameter(Mandatory)][string]$Commit, [string]$Cache, [string]$PretRef = 'master')
$ErrorActionPreference = 'Stop'
$temp = -not $Cache
if ($temp) { $Cache = Join-Path ([IO.Path]::GetTempPath()) "nativemons-pret-$PID" }
New-Item -ItemType Directory -Force $Cache | Out-Null
$script:fetched = 0

function Get-Text([string]$repo, [string]$path, [string]$ref) {
    $f = Join-Path $Cache "$repo\$ref\$($path -replace '/', '\')"
    if (-not (Test-Path -LiteralPath $f)) {
        New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null
        Invoke-WebRequest "https://raw.githubusercontent.com/$repo/$ref/$path" -OutFile $f -UseBasicParsing
        $script:fetched++
    }
    Get-Content -LiteralPath $f -Encoding UTF8
}
function At($map, $k) { if ($null -ne $k -and $map.Contains($k)) { $map[$k] } }
function Norm([string]$s) { ($s.ToLowerInvariant() -replace '_type$', '') -replace '[^a-z0-9]', '' }
function Rows([string]$name) { Get-Content (Join-Path $Data "$name.tsv") -Encoding UTF8 | Where-Object { $_ -and -not $_.StartsWith('#') } | ForEach-Object { , ($_ -split "`t") } }

try {
    # Our tables.
    $typeName = @{}; foreach ($r in Rows types) { $typeName[$r[0]] = $r[1] }
    $species = @{}; foreach ($r in Rows species) { $species[[int]$r[0]] = [pscustomobject]@{ Gen = [int]$r[1]; From = $(if ($r[2]) { [int]$r[2] } else { 0 }) } }
    $typing = @{}; foreach ($r in Rows typing) { $typing[[int]$r[0]] = $r[1] }
    $past = @(Rows typing-past)
    $evo = @(Rows evolutions)
    $groupRegions = @(Rows group-regions)
    $apiName = @{}; foreach ($r in (Get-Text 'PokeAPI/pokeapi' 'data/v2/csv/pokemon_species.csv' $Commit | ConvertFrom-Csv)) { $apiName[[int]$r.id] = $r.identifier }

    function Our-Types([int]$s, [int]$gen) {
        $p = @($past | Where-Object { [int]$_[0] -eq $s -and [int]$_[1] -ge $gen } | Sort-Object { [int]$_[1] } | Select-Object -First 1)
        $ids = if ($p) { $p[0][2] } else { $typing[$s] }
        @($ids -split ',' | ForEach-Object { $typeName[$_] })
    }
    function Rule-Text($r) {
        $g = { param($i) if ($i -lt $r.Count) { $r[$i].Trim() } else { '' } }
        $t = switch (& $g 2) {
            'level-up' { if (& $g 12) { 'friendship' } else { "level $(& $g 4)" } }
            'use-item' { "item $(Norm (& $g 5))" }
            'trade' { if (& $g 6) { "trade holding $(Norm (& $g 6))" } else { 'trade' } }
            default { & $g 2 }
        }
        if ((& $g 2) -eq 'use-item' -and (& $g 6)) { $t += " holding $(Norm (& $g 6))" }
        switch (& $g 15) { '1' { $t += ' atk>def' } '0' { $t += ' atk=def' } '-1' { $t += ' atk<def' } }
        if (& $g 9) { $t += " $(& $g 9)" }
        foreach ($x in @(@(7, 'location'), @(10, 'move'), @(11, 'move-type'), @(13, 'beauty'), @(14, 'affection'), @(16, 'party'), @(17, 'party-type'), @(18, 'trade-for'), @(21, 'gender'))) { if (& $g $x[0]) { $t += " +$($x[1])" } }
        foreach ($x in @(@(19, 'rain'), @(20, 'upside-down'))) { if ((& $g $x[0]) -in '1', 'True') { $t += " +$($x[1])" } }
        $t
    }
    # Evolution pairs as the launcher shows them in a game: (from, to) -> method texts.
    function Our-Evolutions([int]$gen, [int]$groupOrder) {
        $regions = @($groupRegions | Where-Object { [int]$_[0] -eq $groupOrder } | ForEach-Object { $_[1] })
        $pairs = @{}
        foreach ($s in $species.Keys) {
            $from = $species[$s].From
            if ($species[$s].Gen -gt $gen -or $from -eq 0 -or -not $species.Contains($from) -or $species[$from].Gen -gt $gen) { continue }
            $usable = @($evo | Where-Object { [int]$_[0] -eq $from -and [int]$_[1] -eq $s -and [int]$_[3] -le $groupOrder })
            $texts = @()
            if ($usable) {
                $newest = ($usable | ForEach-Object { [int]$_[3] } | Measure-Object -Maximum).Maximum
                $texts = @($usable | Where-Object { [int]$_[3] -eq $newest -and (-not $_[8] -or $regions -contains $_[8]) } | ForEach-Object { Rule-Text $_ })
            }
            $pairs["$from>$s"] = @($texts | Sort-Object -Unique)
        }
        $pairs
    }
    # "const NAME" lines from a pret constants file, numbered from the first const_def's start.
    function Consts([string[]]$lines, [string]$prefix, [string]$stop) {
        $n = $null; $map = [ordered]@{}
        foreach ($l in $lines) {
            if ($null -eq $n -and $l -match '^\s*const_def\s*(\d*)') { $n = if ($Matches[1]) { [int]$Matches[1] } else { 0 }; continue }
            if ($null -eq $n) { continue }
            if ($l -match "^DEF $stop\b") { break }
            if ($l -match "^\s*const $prefix(\w+)") { $map[$Matches[1]] = $n; $n++ }
            elseif ($l -match '^\s*const_skip\s*(\d*)') { $n += $(if ($Matches[1]) { [int]$Matches[1] } else { 1 }) }
        }
        $map
    }
    # Evolution lines per label ("BulbasaurEvosAttacks"), up to the "db 0" that ends them.
    function Evo-Sections([string[]]$lines, [string]$suffix) {
        $sec = @{}; $cur = @(); $open = $false
        foreach ($l in $lines) {
            if ($l -match "^(\w+)${suffix}:") { if (-not $open) { $cur = @() }; $cur += $Matches[1]; $open = $true; $sec[$Matches[1]] = [Collections.ArrayList]::new(); continue }
            if (-not $cur) { continue }
            if ($l -match '^\s*db\s+(EVOLVE_\w+),\s*(.+?)\s*(;.*)?$') { if ($open) { $open = $false; $first = $cur[0]; foreach ($c in $cur) { $sec[$c] = $sec[$first] } }; [void]$sec[$cur[0]].Add(@($Matches[1]) + @($Matches[2] -split '\s*,\s*')); continue }
            if ($l -match '^\s*db\s+0\b') { $open = $false; $cur = @() }
        }
        $sec
    }

    $bad = 0
    function Say([string]$what, [string[]]$diffs, [int]$checked) {
        if ($diffs) { "MISMATCH $what ($($diffs.Count) of $checked)"; $diffs | ForEach-Object { "  $_" }; $script:bad += $diffs.Count } else { "ok       $what ($checked checked)" }
    }
    function Compare-Gen([string]$label, [int]$gen, [int]$groupOrder, $dexOf, [int]$count, $typesOf, $pretEvos) {
        "== $label"
        $d = @(for ($i = 1; $i -le $count; $i++) {
            $p = @($dexOf.GetEnumerator() | Where-Object Value -eq $i | ForEach-Object Key)[0]
            if ((Norm $p) -ne (Norm $apiName[$i])) { "#${i}: pret $p, ours $($apiName[$i])" }
            elseif ($species[$i].Gen -gt $gen) { "#${i}: ours puts $($apiName[$i]) in generation $($species[$i].Gen)" }
        })
        $ourCount = @($species.Keys | Where-Object { $species[$_].Gen -le $gen }).Count
        if ($ourCount -ne $count) { $d += "ours has $ourCount species up to generation $gen, pret $count" }
        Say 'dex order (national number and name)' $d $count
        $d = @(foreach ($i in 1..$count) {
            $p = $typesOf[$i]; if (-not $p) { "#$i $($apiName[$i]): pret has no types read"; continue }
            $o = Our-Types $i $gen
            if (($p -join '/') -ne ($o -join '/')) { "#$i $($apiName[$i]): pret $($p -join '/'), ours $($o -join '/')" }
        })
        Say 'types' $d $count
        $ours = Our-Evolutions $gen $groupOrder
        $keys = @(@($pretEvos.Keys) + @($ours.Keys) | Sort-Object { [int]($_ -split '>')[0] }, { [int]($_ -split '>')[1] } -Unique)
        $d = @(foreach ($k in $keys) {
            $f, $t = $k -split '>'; $n = "$($apiName[[int]$f]) > $($apiName[[int]$t])"
            $p = ($pretEvos[$k] | Sort-Object -Unique) -join ' | '; $o = ($ours[$k] | Sort-Object -Unique) -join ' | '
            if (-not $pretEvos.ContainsKey($k)) { "${n}: only ours ($o)" }
            elseif (-not $ours.ContainsKey($k)) { "${n}: only pret ($p)" }
            elseif ($p -ne $o) { "${n}: pret $p, ours $(if ($o) { $o } else { '(no rule)' })" }
        })
        Say 'evolutions' $d $keys.Count
    }

    # Gen 1: pret/pokered. Species constants are its internal order; DEX_ constants the national number.
    $repo = 'pret/pokered'
    $dex1 = Consts (Get-Text $repo 'constants/pokedex_constants.asm' $PretRef) 'DEX_' 'NUM_POKEMON'
    $internal = Consts (Get-Text $repo 'constants/pokemon_constants.asm' $PretRef) '' 'NUM_POKEMON_INDEXES'
    $byIndex = @{}; foreach ($k in $internal.Keys) { $byIndex[$internal[$k]] = $k }
    $files = @(Get-Text $repo 'data/pokemon/base_stats.asm' $PretRef | Where-Object { $_ -match 'INCLUDE "(data/pokemon/base_stats/[^"]+)"' } | ForEach-Object { $Matches[1] })
    if ($files -notcontains 'data/pokemon/base_stats/mew.asm') { $files += 'data/pokemon/base_stats/mew.asm' }
    $types1 = @{}
    foreach ($f in $files) {
        $t = Get-Text $repo $f $PretRef; $id = $null
        foreach ($l in $t) {
            if (-not $id -and $l -match '^\s*db\s+DEX_(\w+)') { $id = At $dex1 $Matches[1] }
            elseif ($id -and $l -match '^\s*db\s+(\w+),\s*(\w+)\s*;\s*type') { $types1[$id] = @(@(Norm $Matches[1]; Norm $Matches[2]) | Select-Object -Unique); break }
        }
    }
    $lines = Get-Text $repo 'data/pokemon/evos_moves.asm' $PretRef
    $sec = Evo-Sections $lines 'EvosMoves'
    $evos1 = @{}; $i = 0
    foreach ($l in $lines) {
        if ($l -match '^\s*dw\s+(\w+)EvosMoves') { $i++; $from = At $dex1 (At $byIndex $i); if (-not $from) { continue }
            foreach ($m in @(At $sec $Matches[1])) {
                $to = At $dex1 $m[-1]
                $text = switch ($m[0]) { 'EVOLVE_LEVEL' { "level $($m[1])" } 'EVOLVE_ITEM' { "item $(Norm $m[1])" } 'EVOLVE_TRADE' { 'trade' } default { $m[0] } }
                $evos1["$from>$to"] = @($evos1["$from>$to"]) + $text | Where-Object { $_ }
            }
        }
    }
    Compare-Gen 'Gen 1: pret/pokered vs ours as Red and Blue' 1 3 $dex1 151 $types1 $evos1

    # Gen 2: pret/pokecrystal. Its species constants are in national order.
    $repo = 'pret/pokecrystal'
    $dex2 = Consts (Get-Text $repo 'constants/pokemon_constants.asm' $PretRef) '' 'NUM_POKEMON'
    $files = @(Get-Text $repo 'data/pokemon/base_stats.asm' $PretRef | Where-Object { $_ -match 'INCLUDE "(data/pokemon/base_stats/[^"]+)"' } | ForEach-Object { $Matches[1] })
    $types2 = @{}
    foreach ($f in $files) {
        $t = Get-Text $repo $f $PretRef; $id = $null
        foreach ($l in $t) {
            if (-not $id -and $l -match '^\s*db\s+(\w+)\s*;\s*\d+') { $id = At $dex2 $Matches[1] }
            elseif ($id -and $l -match '^\s*db\s+(\w+),\s*(\w+)\s*;\s*type') { $types2[$id] = @(@(Norm $Matches[1]; Norm $Matches[2]) | Select-Object -Unique); break }
        }
    }
    $sec = Evo-Sections (Get-Text $repo 'data/pokemon/evos_attacks.asm' $PretRef) 'EvosAttacks'
    $evos2 = @{}; $i = 0
    foreach ($l in (Get-Text $repo 'data/pokemon/evos_attacks_pointers.asm' $PretRef)) {
        if ($l -match '^\s*dw\s+(\w+)EvosAttacks') { $i++
            foreach ($m in @(At $sec $Matches[1])) {
                $to = At $dex2 $m[-1]
                $text = switch ($m[0]) {
                    'EVOLVE_LEVEL' { "level $($m[1])" }
                    'EVOLVE_ITEM' { "item $(Norm $m[1])" }
                    'EVOLVE_TRADE' { if ($m[1] -eq '-1') { 'trade' } else { "trade holding $(Norm $m[1])" } }
                    'EVOLVE_HAPPINESS' { switch ($m[1]) { 'TR_MORNDAY' { 'friendship day' } 'TR_NITE' { 'friendship night' } default { 'friendship' } } }
                    'EVOLVE_STAT' { "level $($m[1]) " + @{ ATK_GT_DEF = 'atk>def'; ATK_EQ_DEF = 'atk=def'; ATK_LT_DEF = 'atk<def' }[$m[2]] }
                    default { $m[0] }
                }
                $evos2["$i>$to"] = @($evos2["$i>$to"]) + $text | Where-Object { $_ }
            }
        }
    }
    Compare-Gen 'Gen 2: pret/pokecrystal vs ours as Crystal' 2 6 $dex2 251 $types2 $evos2

    ''
    "pret $PretRef, PokeAPI $Commit; $script:fetched files downloaded, the rest from $Cache"
    if ($script:bad) { "$script:bad mismatches"; exit 1 } else { 'No mismatches.'; exit 0 }
} finally { if ($temp) { Remove-Item -LiteralPath $Cache -Recurse -Force -ErrorAction SilentlyContinue } }
