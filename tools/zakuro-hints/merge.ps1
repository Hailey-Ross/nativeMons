# Merges a player's shared Zakuro findings into the definitions branch of the Zakuro fork, nativemons-hints
# (hints\<title id>-<code hash>.hints and index.txt), after checking them. Launchers download changed lists
# from that branch, so -Push puts them in front of every player within hours. A list comes either from
#   - a package the launcher sent to submit.hails.app, approved there (data/approved/<receipt>.package, with its
#     .sig beside it), or
#   - an issue from the GitHub form.
#   merge.ps1 -Package <file> -Branch <checkout of the nativemons-hints branch> [-Roms <folder>] [-Tool <exe>] [-Push]
#   merge.ps1 -Issue 123 -Branch <checkout of the nativemons-hints branch> [-Roms <folder>] [-Tool <exe>] [-Push] [-Close]
# -Roms (a folder of your 3DS dumps) prunes the merged list with prune.ps1, keeping only places 3dsrecomp doesn't find.
param([int]$Issue, [string]$Package, [Parameter(Mandatory)][string]$Branch, [string]$Roms, [string]$Tool, [switch]$Push, [switch]$Close)
$ErrorActionPreference = 'Stop'
$repo = 'Hailey-Ross/nativeMons'
if (($Issue -gt 0) -eq [bool]$Package) { throw 'Give either -Issue or -Package.' }
# The titles 3DSrecomp+Zakuro builds (Recomp.Titles in the launcher).
$titles = '0004000000055D00', '0004000000055E00', '000400000011C400', '000400000011C500', '0004000000164800', '0004000000175E00', '00040000001B5000', '00040000001B5100'

$lines = @()
if ($Package) {
    # Checked again here, whatever the server said (docs/protocol.md of nativemons-submit): read as bytes and
    # never run; only the one layout the launcher writes; signed, by the key inside it, as the .sig beside it says.
    if ((Get-Item -LiteralPath $Package).Length -gt 800KB) { throw 'The package is too large.' }
    $bytes = [IO.File]::ReadAllBytes($Package)
    # Latin-1 maps each byte to one character, so any byte outside printable ASCII shows up here.
    $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
    if ($text -cmatch '[^ -~]') { throw 'The package has bytes the launcher never writes: nothing merged.' }
    $m = [regex]::Match($text, '^\{"v":1,"kind":"zakuro-hints","key":"(?<key>[A-Za-z0-9+/]{87}=)","nonce":"[A-Za-z0-9+/]{43}=","created":[1-9][0-9]{9},"launcher":"(?<launcher>[A-Za-z0-9 .,()\-]{1,80})","zakuro":"(?<zakuro>[0-9a-f]{7,40}|unknown)","body":\{"code":"(?<code>[0-9A-F]{16}-[0-9A-F]{16})","addresses":\[(?<addrs>"[0-9A-F]{8}"(,"[0-9A-F]{8}"){0,65535})\]\}\}$')
    if (-not $m.Success) { throw 'The package is not in the launcher''s layout: nothing merged.' }
    $sigFile = [IO.Path]::ChangeExtension($Package, '.sig')
    if (-not (Test-Path -LiteralPath $sigFile)) { throw "No signature beside it ($sigFile): nothing merged." }
    $sigText = [IO.File]::ReadAllText($sigFile, [Text.Encoding]::ASCII).Trim()
    if ($sigText -notmatch '^[A-Za-z0-9+/]{86}==$') { throw 'The signature file is not a signature: nothing merged.' }
    $kb = [Convert]::FromBase64String($m.Groups['key'].Value)
    if ($kb.Length -ne 65 -or $kb[0] -ne 4) { throw 'The package''s key is not a P-256 point: nothing merged.' }
    $q = New-Object Security.Cryptography.ECPoint
    $q.X = [byte[]]$kb[1..32]; $q.Y = [byte[]]$kb[33..64]
    $ep = New-Object Security.Cryptography.ECParameters
    $ep.Curve = [Security.Cryptography.ECCurve+NamedCurves]::nistP256; $ep.Q = $q
    $ok = $false
    try { $ec = [Security.Cryptography.ECDsa]::Create($ep); $ok = $ec.VerifyData($bytes, [Convert]::FromBase64String($sigText), [Security.Cryptography.HashAlgorithmName]::SHA256) } catch { $ok = $false }
    if (-not $ok) { throw 'The signature does not match the package: nothing merged.' }
    $versions = "$($m.Groups['launcher'].Value), Zakuro $($m.Groups['zakuro'].Value)"
    $code = $m.Groups['code'].Value
    $lines = $m.Groups['addrs'].Value -split ',' | ForEach-Object { $_.Trim('"') }
    $source = "package $([IO.Path]::GetFileNameWithoutExtension($Package))"
} else {
    $i = gh issue view $Issue -R $repo --json title,body,labels | ConvertFrom-Json
    if (-not ($i.labels.name -contains 'zakuro-hints')) { throw "Issue $Issue isn't labelled zakuro-hints." }
    $code = [regex]::Match($i.body, '### Code version\s+([0-9A-Fa-f]{16}-[0-9A-Fa-f]{16})').Groups[1].Value.ToUpperInvariant()
    if (-not $code) { throw 'No code version (<title id>-<code hash>) in the issue.' }
    # Which launcher and Zakuro made it (older forms don't have the field).
    $versions = [regex]::Match($i.body, '### Versions\s+([^\r\n]+)').Groups[1].Value.Trim()
    if (-not $versions -or $versions -eq '_No response_') { $versions = 'not given' }
    $url = [regex]::Match($i.body, 'https://github\.com/user-attachments/files/\d+/[^\s\)\]]+').Value
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "zakuro-hints-$Issue.txt"
    if ($url) { Invoke-WebRequest -UseBasicParsing $url -OutFile $tmp }
    else {
        # No file attached: the lines pasted into the form's file box (in a code block or not).
        $box = [regex]::Match($i.body, '### The \.hints file\s+(.*?)(\n### |\z)', 'Singleline').Groups[1].Value
        $box = ($box -replace '```[a-z]*', '').Trim()
        if (-not $box) { throw 'No attached file and no pasted list in the issue.' }
        [IO.File]::WriteAllText($tmp, $box)
    }
    if ((Get-Item $tmp).Length -gt 2MB) { Remove-Item $tmp; throw 'The file is over 2 MB: not a hint list.' }
    $lines = Get-Content $tmp
    Remove-Item $tmp
    $source = "issue $Issue"
}
if ($titles -notcontains $code.Substring(0, 16)) { throw "Title $($code.Substring(0, 16)) isn't one 3DSrecomp+Zakuro builds." }

$bad = 0; $got = New-Object System.Collections.Generic.List[uint32]
foreach ($line in $lines) {
    $l = $line.Trim()
    if ($l -eq '' -or $l.StartsWith('#')) { continue }
    if ($l -notmatch '^(0x)?([0-9A-Fa-f]{1,8})$') { $bad++; continue }
    $a = [Convert]::ToUInt32($Matches[2], 16)
    # The code of a 3DS title starts at 0x00100000; hints point into it (3dsrecomp keeps only those inside the code).
    if ($a -lt 0x00100000 -or $a -ge 0x10000000) { $bad++; continue }
    $got.Add($a)
}
if ($bad -gt 0) { throw "$bad lines aren't addresses in a game's code: nothing merged." }
if ($got.Count -eq 0) { throw 'The list has no addresses.' }

if ((git -C $Branch rev-parse --abbrev-ref HEAD) -ne 'nativemons-hints') { throw "$Branch isn't on the nativemons-hints branch." }
git -C $Branch pull -q --ff-only
$dir = Join-Path $Branch 'hints'
New-Item -ItemType Directory -Force $dir | Out-Null
$file = Join-Path $dir "$code.hints"
$have = New-Object System.Collections.Generic.SortedSet[uint32]
if (Test-Path $file) { foreach ($l in Get-Content $file) { if ($l -match '^[0-9A-F]{8}$') { [void]$have.Add([Convert]::ToUInt32($l, 16)) } } }
$old = New-Object System.Collections.Generic.SortedSet[uint32] (, $have)
foreach ($a in $got) { [void]$have.Add($a) }
# LF only: index.txt checksums the exact bytes the launcher downloads.
[IO.File]::WriteAllText($file, (($have | ForEach-Object { $_.ToString('X8') + "`n" }) -join ''))
if ($Roms) {
    $pruneArgs = @{ Branch = $Branch; Roms = $Roms; Only = $code }
    if ($Tool) { $pruneArgs.Tool = $Tool }
    & (Join-Path $PSScriptRoot 'prune.ps1') @pruneArgs
    $have = New-Object System.Collections.Generic.SortedSet[uint32]
    foreach ($l in Get-Content $file) { if ($l -match '^[0-9A-F]{8}$') { [void]$have.Add([Convert]::ToUInt32($l, 16)) } }
}
# The list's places this one brought, after any pruning.
$added = @($have | Where-Object { -not $old.Contains($_) }).Count
$index = Get-ChildItem $dir -Filter *.hints | Sort-Object Name | ForEach-Object { "$($_.Name) $((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())`n" }
[IO.File]::WriteAllText((Join-Path $Branch 'index.txt'), ($index -join ''))
"${source}: $($got.Count) addresses for $code, $added new; $file now holds $($have.Count). Made by: $versions."
if ($Push -and (git -C $Branch status --porcelain)) {
    git -C $Branch add hints index.txt
    git -C $Branch commit -q -m "Findings from nativeMons $source for $code" -m "Made by: $versions"
    git -C $Branch push -q origin nativemons-hints
    'Pushed: launchers pick it up at their next check.'
}
if ($Close -and $Issue -gt 0) {
    gh issue comment $Issue -R $repo --body "Thank you! $added new places from this list are in the shared list for $code, and reach everyone's launcher at its next check, which rebuilds the game quietly to cover them."
    gh issue close $Issue -R $repo
}
