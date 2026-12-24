# Builds the game-aware Pokedex tables the launcher embeds (launcher-rs/crates/nm-core/data/pokedex) from PokeAPI's
# published CSV data, pinned to one PokeAPI commit. Only a developer runs this; players never call PokeAPI for it.
#   build.ps1 [-Commit <PokeAPI commit>]
#   build.ps1 -VerifyAgainstPret [-PretCache <folder>]   (compares the tables with pret's Red and Crystal; see pret-verify.ps1)
# Downloads about 5 MB into a temp folder, writes small TSVs, prints their sizes and deletes the temp folder.
# corrections.txt fixes known PokeAPI mistakes; each one applied is printed.
param([string]$Commit = 'acf7a9d3a061c6865648e8dc6ce970ae664962fc', [switch]$VerifyAgainstPret, [string]$PretCache)
$ErrorActionPreference = 'Stop'
$out = Join-Path $PSScriptRoot '..\..\launcher-rs\crates\nm-core\data\pokedex'
if ($VerifyAgainstPret) { & (Join-Path $PSScriptRoot 'pret-verify.ps1') -Data $out -Commit $Commit -Cache $PretCache; exit $LASTEXITCODE }
$fixes = @(Get-Content (Join-Path $PSScriptRoot 'corrections.txt') | ForEach-Object { ($_ -replace '#.*$', '').Trim() } | Where-Object { $_ } | ForEach-Object {
    if ($_ -notmatch '^(\S+)\s+(\S+)\s+(\S+)\s+(\S*)\s+->\s+(\S*)$') { throw "corrections.txt: can't read '$_'" }
    $keys = [ordered]@{}; foreach ($kv in $Matches[2] -split ',') { $k, $v = $kv -split '=', 2; $keys[$k] = $v }
    [pscustomobject]@{ Line = $_; Table = $Matches[1]; Keys = $keys; Column = $Matches[3]; Was = $Matches[4]; Now = $Matches[5]; Done = $false }
})
# A table's rows with its corrections applied; a correction that matches no row, or a row whose value isn't the
# expected PokeAPI value, stops the build.
function Repair-Rows([string]$name, [string]$head, $rows) {
    $mine = @($fixes | Where-Object Table -eq $name)
    if (-not $mine) { return $rows }
    $cols = @($head -split ' ' | Where-Object { $_ -and $_ -notmatch '^\(' })
    $rows = @($rows | ForEach-Object { $_ })
    foreach ($f in $mine) {
        $at = [array]::IndexOf($cols, $f.Column)
        if ($at -lt 0) { throw "corrections.txt: $name has no column '$($f.Column)': $($f.Line)" }
        $hits = @(for ($i = 0; $i -lt $rows.Count; $i++) {
            $c = $rows[$i] -split "`t"
            $ok = $true; foreach ($k in $f.Keys.Keys) { $j = [array]::IndexOf($cols, $k); if ($j -lt 0) { throw "corrections.txt: $name has no column '$k': $($f.Line)" }; if ($c[$j] -ne $f.Keys[$k]) { $ok = $false; break } }
            if ($ok) { $i }
        })
        if ($hits.Count -ne 1) { throw "corrections.txt no longer matches ($($hits.Count) rows have those keys): $($f.Line)" }
        $c = $rows[$hits[0]] -split "`t"
        if ($c[$at] -ne $f.Was) { throw "corrections.txt no longer matches (PokeAPI now says '$($c[$at])'): $($f.Line)" }
        $c[$at] = $f.Now; $rows[$hits[0]] = $c -join "`t"; $f.Done = $true
        Write-Host "Corrected: $($f.Line)"
    }
    , $rows
}
$tmp = Join-Path ([IO.Path]::GetTempPath()) "nativemons-pokedex-$PID"
New-Item -ItemType Directory -Force $out, $tmp | Out-Null
$base = "https://raw.githubusercontent.com/PokeAPI/pokeapi/$Commit"
$files = 'types', 'type_efficacy', 'type_efficacy_past', 'pokemon_types', 'pokemon_types_past', 'pokemon_species',
    'pokemon_evolution', 'evolution_triggers', 'items', 'moves', 'locations', 'location_areas', 'version_group_regions',
    'versions', 'version_groups', 'encounters', 'encounter_slots', 'encounter_methods', 'encounter_condition_values',
    'encounter_condition_value_map', 'location_names', 'location_area_prose'
try {
    foreach ($f in $files) { Invoke-WebRequest "$base/data/v2/csv/$f.csv" -OutFile "$tmp\$f.csv" -UseBasicParsing }
    Invoke-WebRequest "$base/LICENSE.md" -OutFile "$out\LICENSE-pokeapi.txt" -UseBasicParsing
    $csv = @{}; foreach ($f in $files) { $csv[$f] = Import-Csv "$tmp\$f.csv" }
    $lf = "`n"
    function Write-Tsv([string]$name, [string]$head, $rows) {
        $rows = Repair-Rows $name $head $rows
        $p = Join-Path $out "$name.tsv"
        [IO.File]::WriteAllText($p, "# $head$lf" + (($rows | ForEach-Object { $_ }) -join $lf) + $lf, [Text.UTF8Encoding]::new($false))
    }
    $byId = { param($t) $h = @{}; foreach ($r in $csv[$t]) { $h[$r.id] = $r }; $h }

    # The 18 battle types (ids 1-18) and the generation each arrived in.
    $types = $csv.types | Where-Object { [int]$_.id -le 18 }
    Write-Tsv types 'id name generation' ($types | ForEach-Object { "$($_.id)`t$($_.identifier)`t$($_.generation_id)" })
    Write-Tsv efficacy 'attack defend percent (today)' ($csv.type_efficacy | Where-Object { [int]$_.damage_type_id -le 18 -and [int]$_.target_type_id -le 18 -and $_.damage_factor -ne '100' } |
        ForEach-Object { "$($_.damage_type_id)`t$($_.target_type_id)`t$($_.damage_factor)" })
    Write-Tsv efficacy-past 'attack defend percent last-generation' ($csv.type_efficacy_past | ForEach-Object { "$($_.damage_type_id)`t$($_.target_type_id)`t$($_.damage_factor)`t$($_.generation_id)" })

    # Typing of each species' default form today, and past typings.
    $maxSpecies = ($csv.pokemon_species | Measure-Object { [int]$_.id } -Maximum).Maximum
    $typing = $csv.pokemon_types | Where-Object { [int]$_.pokemon_id -le $maxSpecies } | Group-Object pokemon_id |
        ForEach-Object { "$($_.Name)`t" + (($_.Group | Sort-Object { [int]$_.slot } | ForEach-Object type_id) -join ',') } | Sort-Object { [int]($_ -split "`t")[0] }
    Write-Tsv typing 'species types (today, slot order)' $typing
    Write-Tsv typing-past 'species last-generation types' ($csv.pokemon_types_past | Where-Object { [int]$_.pokemon_id -le $maxSpecies } | Group-Object pokemon_id, generation_id |
        ForEach-Object { $g = $_.Group; "$($g[0].pokemon_id)`t$($g[0].generation_id)`t" + (($g | Sort-Object { [int]$_.slot } | ForEach-Object type_id) -join ',') })

    # Species: generation, what it evolves from, baby, capture rate, legendary, mythical.
    Write-Tsv species 'species generation evolves-from baby capture-rate legendary mythical' ($csv.pokemon_species | Sort-Object { [int]$_.id } |
        ForEach-Object { "$($_.id)`t$($_.generation_id)`t$($_.evolves_from_species_id)`t$($_.is_baby)`t$($_.capture_rate)`t$($_.is_legendary)`t$($_.is_mythical)" })

    # Evolution rules with names resolved; the version group as its order.
    $items = & $byId items; $moves = & $byId moves; $locs = & $byId locations; $trig = & $byId evolution_triggers; $vgs = & $byId version_groups; $tnames = & $byId types
    $name = { param($h, $id) if ($id -and $h[$id]) { $h[$id].identifier } else { '' } }
    $evo = foreach ($e in $csv.pokemon_evolution) {
        $sp = $csv.pokemon_species | Where-Object id -eq $e.evolved_species_id
        $vgo = if ($e.version_group_id -and $vgs[$e.version_group_id]) { $vgs[$e.version_group_id].order } else { '' }
        $region = if ($e.location_id -and $locs[$e.location_id]) { $locs[$e.location_id].region_id } else { '' }
        @($sp.evolves_from_species_id, $e.evolved_species_id, (& $name $trig $e.evolution_trigger_id), $vgo, $e.minimum_level,
          (& $name $items $e.trigger_item_id), (& $name $items $e.held_item_id), (& $name $locs $e.location_id), $region,
          $e.time_of_day, (& $name $moves $e.known_move_id), (& $name $tnames $e.known_move_type_id), $e.minimum_happiness, $e.minimum_beauty,
          $e.minimum_affection, $e.relative_physical_stats, $e.party_species_id, (& $name $tnames $e.party_type_id),
          $e.trade_species_id, $e.needs_overworld_rain, $e.turn_upside_down, $e.gender_id) -join "`t"
    }
    Write-Tsv evolutions 'from to trigger group-order level item held location region time move move-type happiness beauty affection physical party-species party-type trade-species rain upside-down gender' $evo
    Write-Tsv group-regions 'group-order region' ($csv.version_group_regions | ForEach-Object { "$($vgs[$_.version_group_id].order)`t$($_.region_id)" })

    # Wild encounters for our versions only, summed per species, version, area, method and conditions.
    $ours = 'red', 'blue', 'yellow', 'gold', 'silver', 'crystal', 'ruby', 'sapphire', 'emerald', 'firered', 'leafgreen', 'diamond', 'pearl',
        'platinum', 'heartgold', 'soulsilver', 'black', 'white', 'black-2', 'white-2', 'x', 'y', 'omega-ruby', 'alpha-sapphire', 'sun', 'moon',
        'ultra-sun', 'ultra-moon'
    $ver = @{}; foreach ($v in $csv.versions) { if ($ours -contains $v.identifier) { $ver[$v.id] = $v.identifier } }
    if ($ver.Count -ne $ours.Count) { throw "PokeAPI is missing a version: found $($ver.Count) of $($ours.Count)." }
    $slots = & $byId encounter_slots; $methods = & $byId encounter_methods; $areas = & $byId location_areas; $cvals = & $byId encounter_condition_values
    $cond = @{}; foreach ($m in $csv.encounter_condition_value_map) { $cond[$m.encounter_id] += @($cvals[$m.encounter_condition_value_id].identifier) }
    # PokeAPI's English place names (Bill's house, not bills-house); the slug only when it has none.
    $locName = @{}; foreach ($n in $csv.location_names) { if ($n.local_language_id -eq '9') { $locName[$n.location_id] = $n.name } }
    $areaName = @{}; foreach ($n in $csv.location_area_prose) { if ($n.local_language_id -eq '9') { $areaName[$n.location_area_id] = $n.name } }
    # Location: its English name. Area: PokeAPI's English text only when it spells the same words as the slug
    # (keeps "Bill's house", "1F"); its other area texts are uneven ("Road 207"), so otherwise the slug titled.
    $plain = { param($s) (($s.Normalize([Text.NormalizationForm]::FormD) -replace '\p{Mn}', '').ToLowerInvariant() -replace '[^a-z0-9]', '') }
    $titled = { param($s) (($s -split '-') | ForEach-Object { if ($_ -match '^b?\d+f$') { $_.ToUpperInvariant() } elseif ($_) { $_.Substring(0, 1).ToUpperInvariant() + $_.Substring(1) } }) -join ' ' }
    $placeName = { param($a)
        $loc = if ($locName[$a.location_id]) { $locName[$a.location_id] } else { & $titled $locs[$a.location_id].identifier }
        if (-not $a.identifier -or $a.identifier -eq 'area') { return $loc }
        $area = & $titled $a.identifier
        # Its punctuation only; its capitals are uneven ("west gate"), so each word starts with a capital here.
        if ($areaName[$a.id] -match '\(([^()]+)\)\s*$' -and (& $plain $Matches[1]) -eq (& $plain $a.identifier)) {
            $area = [regex]::Replace($Matches[1], '(?<=^|[ /])\w+', { param($w) if ($w.Value -match '^b?\d+f$') { $w.Value.ToUpperInvariant() } else { $w.Value.Substring(0, 1).ToUpperInvariant() + $w.Value.Substring(1) } })
        }
        "$loc ($area)"
    }
    $agg = [ordered]@{}
    foreach ($e in $csv.encounters) {
        if (-not $ver.ContainsKey($e.version_id) -or [int]$e.pokemon_id -gt $maxSpecies) { continue }
        $s = $slots[$e.encounter_slot_id]; $a = $areas[$e.location_area_id]
        $place = & $placeName $a
        $c = ($cond[$e.id] | Sort-Object -Unique) -join ','
        $k = "$($e.pokemon_id)`t$($ver[$e.version_id])`t$place`t$($methods[$s.encounter_method_id].identifier)`t$c"
        $r = if ($s.rarity) { [int]$s.rarity } else { 0 }
        if ($agg.Contains($k)) { $x = $agg[$k]; $x[0] = [Math]::Min($x[0], [int]$e.min_level); $x[1] = [Math]::Max($x[1], [int]$e.max_level); $x[2] += $r }
        else { $agg[$k] = @([int]$e.min_level, [int]$e.max_level, $r) }
    }
    Write-Tsv encounters 'species version place method conditions min-level max-level chance' ($agg.GetEnumerator() |
        ForEach-Object { "$($_.Key)`t$($_.Value[0])`t$($_.Value[1])`t$([Math]::Min(100, $_.Value[2]))" })

    $left = @($fixes | Where-Object { -not $_.Done }); if ($left) { throw "corrections.txt names a table that wasn't written: $($left[0].Line)" }
    "PokeAPI commit $Commit"
    Get-ChildItem $out | ForEach-Object { '{0,-24} {1,10:N0} bytes' -f $_.Name, $_.Length }
} finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
