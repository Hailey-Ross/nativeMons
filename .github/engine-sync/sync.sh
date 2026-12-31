#!/usr/bin/env bash
# Pulls upstream engine updates into the forks and moves nativeMons' pins on dev (notes/engine-sync.md).
# Runs in a nativeMons checkout of dev. Needs GH_TOKEN (the sync App's token) and BOT_NAME/BOT_EMAIL.
# DRY_RUN=1 pushes nothing and opens no issues: run it in a throwaway clone, as it edits the checkout.
set -euo pipefail

OWNER=Hailey-Ross
MAIN=$OWNER/nativeMons
REPO_DIR=$(pwd)
WORK=${WORK:-$(mktemp -d)}; mkdir -p "$WORK"
DRY=${DRY_RUN:-0}
CHANGES=()
PROBLEMS=0

say() { echo "::notice::$*" 2>/dev/null || echo "$*"; }
run() { if [ "$DRY" = 1 ]; then echo "[dry run] $*"; else "$@"; fi; }
url() { echo "https://x-access-token:${GH_TOKEN}@github.com/$1.git"; }

# One open issue per problem: a second night with the same problem doesn't open another.
problem() {
  local title="Engine sync: $1" body=$2
  PROBLEMS=$((PROBLEMS + 1))
  echo "PROBLEM: $title"; echo "$body"
  [ "$DRY" = 1 ] && return 0
  # An open issue, or one closed as not planned (a release we chose to skip), stops a repeat.
  if [ -z "$(gh issue list -R "$MAIN" --state all --search "in:title \"$title\"" --json title,state,stateReason --jq ".[] | select(.title == \"$title\" and (.state == \"OPEN\" or .stateReason == \"NOT_PLANNED\")) | .title")" ]; then
    gh issue create -R "$MAIN" --title "$title" --body "$body" >/dev/null
  fi
}

# Upstream commits onto the liaison branch (fast-forward only), then the liaison into hails-additions (clean only).
# Writes the head the nativeMons pin should follow to $WORK/<name>.head, or nothing when the fork can't move.
sync_fork() {
  local name=$1 fork=$2 upstream=$3 liaison=$4 additions=$5
  local dir=$WORK/$name
  rm -rf "$dir"; : > "$WORK/$name.head"
  git clone -q --filter=blob:none --no-checkout "$(url "$fork")" "$dir"
  git -C "$dir" remote add upstream "https://github.com/$upstream.git"
  git -C "$dir" fetch -q upstream "$liaison"
  local ours theirs
  ours=$(git -C "$dir" rev-parse "origin/$liaison"); theirs=$(git -C "$dir" rev-parse "upstream/$liaison")
  if [ "$ours" != "$theirs" ]; then
    if ! git -C "$dir" merge-base --is-ancestor "$ours" "$theirs"; then
      problem "$name $liaison can't fast-forward" "\`$fork\` \`$liaison\` has commits upstream \`$upstream\` doesn't. The liaison branch only fast-forwards, so this needs a look by hand."
      return 0
    fi
    local count; count=$(git -C "$dir" rev-list --count "$ours..$theirs")
    run git -C "$dir" push -q origin "$theirs:refs/heads/$liaison"
    CHANGES+=("$name: $count upstream commit(s) onto $liaison (${theirs:0:9})")
  fi
  if [ "$additions" = 0 ]; then echo "$theirs" > "$WORK/$name.head"; return 0; fi

  git -C "$dir" checkout -q -B hails-additions origin/hails-additions
  # additions=release: our work follows upstream's stable releases, not every commit (user, 2026-11-10).
  local release=""
  if [ "$additions" = release ]; then
    release=$(gh api "repos/$upstream/releases/latest" --jq .tag_name 2>/dev/null || true)
    if [ -z "$release" ]; then problem "$name has no upstream release" "\`gh api repos/$upstream/releases/latest\` returned nothing."; return 0; fi
    git -C "$dir" fetch -q upstream "refs/tags/$release:refs/tags/$release"
    theirs=$(git -C "$dir" rev-parse "$release^{commit}")
    liaison=$release
  fi
  if git -C "$dir" merge-base --is-ancestor "$theirs" HEAD; then git -C "$dir" rev-parse HEAD > "$WORK/$name.head"; return 0; fi
  fetch_missing "$dir" "$(git -C "$dir" merge-base HEAD "$theirs")" HEAD "$theirs"
  git -C "$dir" -c user.name="$BOT_NAME" -c user.email="$BOT_EMAIL" \
    merge -q --no-ff --no-edit -m "Merge upstream $liaison (${theirs:0:9})" "$theirs" > "$WORK/$name.merge" 2>&1 || true
  if [ -f "$dir/.git/MERGE_HEAD" ]; then
    # Gen1Recomp only: upstream changing a file we removed for the licence keeps it removed. Anything else stops.
    local left=""
    while IFS= read -r line; do
      local code=${line:0:2} path=${line:3}
      if [ "$name" = Gen1Recomp ] && [ "$code" = "DU" ] && removed_path "$path"; then
        git -C "$dir" rm -q -- "$path"
      else
        left+="$code $path"$'\n'
      fi
    done < <(git -C "$dir" status --porcelain | grep -E '^(DD|AU|UD|UA|DU|AA|UU) ')
    if [ -n "$left" ]; then
      git -C "$dir" merge --abort
      problem "$name merge has conflicts" "Merging \`$liaison\` (${theirs:0:9}) into \`hails-additions\` in \`$fork\` conflicts on:"$'\n```\n'"$left"'```'$'\n'"Nothing was pushed. Merge by hand (skill upstream-sync)."
      return 0
    fi
    git -C "$dir" -c user.name="$BOT_NAME" -c user.email="$BOT_EMAIL" commit -q --no-edit
  fi
  if ! git -C "$dir" merge-base --is-ancestor "$theirs" HEAD; then
    problem "$name merge failed" "Merging \`$liaison\` (${theirs:0:9}) into \`hails-additions\` in \`$fork\` didn't complete. Nothing was pushed."$'\n```\n'"$(tail -n 15 "$WORK/$name.merge")"$'\n```'
    return 0
  fi
  # Launcher files upstream added since: out again, in the merge itself.
  if [ "$name" = Gen1Recomp ]; then
    local added=(); mapfile -t added < <(git -C "$dir" ls-files | while IFS= read -r line; do if removed_path "$line"; then echo "$line"; fi; done)
    if [ ${#added[@]} -gt 0 ]; then
      git -C "$dir" rm -q -- "${added[@]}"
      git -C "$dir" -c user.name="$BOT_NAME" -c user.email="$BOT_EMAIL" commit -q --amend --no-edit
    fi
  fi
  # A licence change, or a removed file back, always needs a person. The emulators' own licence files only: their
  # merges touch hundreds of licence headers and helper scripts.
  local touched licences='(^|/)licen[cs]e'; touched=$(git -C "$dir" diff --name-only origin/hails-additions HEAD)
  case $name in Azahar|AzaharPlus) licences='^(licen[cs]e|LICEN[CS]E)(\.txt|\.md)?$|^misc/licenses/' ;; esac
  if echo "$touched" | grep -qiE "$licences"; then
    problem "$name licence changed upstream" "Upstream changed a licence file in \`$fork\`: re-read it (skill licence-and-credits) and merge by hand."$'\n```\n'"$(echo "$touched" | grep -iE 'licen[cs]e')"$'\n```'
    return 0
  fi
  if [ "$name" = Gen1Recomp ]; then
    if ! out=$(sh "$dir/tools/nativemons/check-removed.sh" 2>&1); then
      problem "$name merge brings back removed launcher files" "$out"
      return 0
    fi
  fi
  # The emulators' build names the upstream release it's based on.
  if [ -n "$release" ]; then
    local wf=.github/workflows/nativemons-windows-release.yml
    git -C "$dir" checkout -q HEAD -- "$wf"
    # Quoted: YAML reads a bare 2127.0 as the number 2127.
    sed -i "s/^\(      UPSTREAM_TAG: \).*/\1\"$release\"/" "$dir/$wf"
    if ! git -C "$dir" diff --quiet -- "$wf"; then
      git -C "$dir" add -- "$wf"
      git -C "$dir" -c user.name="$BOT_NAME" -c user.email="$BOT_EMAIL" commit -q -m "Windows release: based on $release"
    fi
  fi
  run git -C "$dir" push -q origin HEAD:refs/heads/hails-additions
  CHANGES+=("$name: merged into hails-additions ($(git -C "$dir" rev-parse --short=9 HEAD))")
  git -C "$dir" rev-parse HEAD > "$WORK/$name.head"
}

# The clones leave file contents out until needed. A merge then asks GitHub for files it has just written itself, which
# fails, so everything the merge reads is fetched first.
fetch_missing() {
  local dir=$1 missing; shift
  missing=$(git -C "$dir" rev-list --objects --no-walk --missing=print "$@" | sed -n 's/^?//p')
  [ -z "$missing" ] || git -C "$dir" fetch -q --no-tags --no-write-fetch-head --stdin origin <<< "$missing"
}

# The paths tools/nativemons/check-removed.sh keeps out of Gen1Recomp.
removed_path() {
  case $1 in
    src/import/LauncherView.lua|src/import/LauncherSettings.lua|src/import/OnlinePanel.lua|src/import/CartLabelArt.lua|\
    src/import/LauncherIntro.lua|src/import/LauncherPhoenix.lua|src/import/LauncherScene.lua|src/import/LauncherTheme.lua|\
    src/import/CartShape.lua|src/import/RomImporter.lua|src/mods/LauncherMods.lua|src/import/online/*|assets/launcher/*|assets/labels/*) return 0 ;;
  esac
  return 1
}

pin_submodule() {
  local name=$1 path=$2 sha=$3
  [ -z "$sha" ] && return 0
  local now; now=$(git -C "$REPO_DIR" ls-tree HEAD "$path" | awk '{print $3}')
  [ "$now" = "$sha" ] && return 0
  git -C "$REPO_DIR" update-index --cacheinfo "160000,$sha,$path"
  CHANGES+=("$name pin: ${now:0:9} -> ${sha:0:9}")
}

# gen4recomp publishes windows-<sha9> from each push to hails-additions; nativeMons downloads that release.
pin_gen4recomp() {
  local head=$1 waited=0
  [ -z "$head" ] && return 0
  local tag="windows-${head:0:9}" now
  now=$(grep -oE "windows-[0-9a-f]+" "$REPO_DIR/launcher/build-all.ps1" | head -1)
  [ "$now" = "$tag" ] && return 0
  if [ "$DRY" != 1 ]; then
    # Its build takes up to two hours. A push it ignores (docs only) starts no run, and the pin stays.
    while ! gh release view "$tag" -R "$OWNER/gen4recomp" >/dev/null 2>&1; do
      local state; state=$(gh run list -R "$OWNER/gen4recomp" --workflow windows-release.yml --commit "$head" --json status,conclusion --jq '.[0] | "\(.status) \(.conclusion)"' 2>/dev/null || true)
      if [ -z "$state" ] && [ $waited -ge 300 ]; then say "gen4recomp: no build for ${head:0:9}, pin stays $now"; return 0; fi
      case $state in "completed failure"*|"completed cancelled"*) problem "gen4recomp build failed" "The Windows release build of \`hails-additions\` ${head:0:9} didn't finish. The pin stays \`$now\`."; return 0 ;; esac
      [ $waited -ge 9000 ] && { problem "gen4recomp build took too long" "No release \`$tag\` after 2.5 hours. The pin stays \`$now\`."; return 0; }
      sleep 60; waited=$((waited + 60))
    done
  fi
  sed -i "s/$now/$tag/g" "$REPO_DIR/launcher/build-all.ps1" "$REPO_DIR/.github/actions/build-package/action.yml"
  CHANGES+=("gen4recomp pin: $now -> $tag")
}

# 3DSrecomp+Zakuro: our zakuro fork publishes windows-<sha9> (Zakuro and nativemons-recomp) from each push to
# hails-additions; packages download the one pinned as zakuroRelease / ZAKURO_RELEASE.
pin_zakuro() {
  local head=$1 waited=0 repo=$OWNER/zakuro
  [ -z "$head" ] && return 0
  local tag="windows-${head:0:9}" now
  now=$(grep -oP "zakuroRelease = '\K[^']+" "$REPO_DIR/launcher/build-all.ps1")
  [ "$now" = "$tag" ] && return 0
  if [ "$DRY" != 1 ]; then
    while ! gh release view "$tag" -R "$repo" >/dev/null 2>&1; do
      local state; state=$(gh run list -R "$repo" --workflow nativemons-windows-release.yml --commit "$head" --json status,conclusion --jq '.[0] | "\(.status) \(.conclusion)"' 2>/dev/null || true)
      if [ -z "$state" ] && [ $waited -ge 300 ]; then say "Zakuro: no build for ${head:0:9}, pin stays $now"; return 0; fi
      case $state in "completed failure"*|"completed cancelled"*) problem "Zakuro build failed" "The Windows release build of \`hails-additions\` ${head:0:9} in \`$repo\` didn't finish. The pin stays \`$now\`."; return 0 ;; esac
      [ $waited -ge 5400 ] && { problem "Zakuro build took too long" "No release \`$tag\` in \`$repo\` after 1.5 hours. The pin stays \`$now\`."; return 0; }
      sleep 60; waited=$((waited + 60))
    done
  fi
  sed -i "s/zakuroRelease = '$now'/zakuroRelease = '$tag'/" "$REPO_DIR/launcher/build-all.ps1"
  sed -i "s/ZAKURO_RELEASE: \"$now\"/ZAKURO_RELEASE: \"$tag\"/" "$REPO_DIR/.github/actions/build-package/action.yml"
  CHANGES+=("3DSrecomp+Zakuro pin: $now -> $tag")
}

# Azahar and AzaharPlus publish windows-<sha9> from each push to hails-additions. The launcher downloads it when a
# player installs the emulator, checked against the sha256 pinned beside its tag in nm-core's emu3ds.rs (ALL).
pin_emulator() {
  local name=$1 repo=$2 id=$3 asset=$4 head=$5 waited=0
  [ -z "$head" ] && return 0
  local rs=$REPO_DIR/launcher-rs/crates/nm-core/src/emu3ds.rs tag="windows-${head:0:9}" line now old
  # One line per platform's file (emu3ds.rs ALL for Windows and for Linux), told apart by the asset name.
  line=$(grep "id: \"$id\"," "$rs" | grep -F "\"$asset\"" || true)
  now=$(echo "$line" | grep -oE 'windows-[0-9a-f]{9}' | head -1 || true)
  old=$(echo "$line" | grep -oP 'sha256: Some\("\K[0-9a-f]{64}' | head -1 || true)
  [ "$now" = "$tag" ] && return 0
  if [ "$DRY" != 1 ]; then
    while ! gh release view "$tag" -R "$repo" >/dev/null 2>&1; do
      local state; state=$(gh run list -R "$repo" --workflow nativemons-windows-release.yml --commit "$head" --json status,conclusion --jq '.[0] | "\(.status) \(.conclusion)"' 2>/dev/null || true)
      if [ -z "$state" ] && [ $waited -ge 300 ]; then say "$name: no build for ${head:0:9}, pin stays $now"; return 0; fi
      case $state in "completed failure"*|"completed cancelled"*) problem "$name build failed" "The Windows release build of \`hails-additions\` ${head:0:9} in \`$repo\` didn't finish. The launcher's pin stays \`$now\`."; return 0 ;; esac
      [ $waited -ge 7200 ] && { problem "$name build took too long" "No release \`$tag\` in \`$repo\` after 2 hours. The pin stays \`$now\`."; return 0; }
      sleep 60; waited=$((waited + 60))
    done
  fi
  local digest; digest=$(gh api "repos/$repo/releases/tags/$tag" --jq ".assets[] | select(.name == \"$asset\") | .digest" 2>/dev/null | sed 's/^sha256://')
  if [ -z "$digest" ] || [ -z "$now" ] || [ -z "$old" ]; then say "$name: release $tag or its pin not found, pin stays $now"; return 0; fi
  sed -i "/id: \"$id\",.*\"$asset\"/ { s/$now/$tag/; s/$old/$digest/ }" "$rs"
  CHANGES+=("$name pin ($asset): $now -> $tag")
}

# Pinned releases: a re-upload under the same tag just needs a rebuild; a new tag needs testing by hand first.
check_releases() {
  local pins=$REPO_DIR/.github/engine-sync/pins.txt
  local fulldex_tag digest newest
  fulldex_tag=$(grep -oP "fulldexRelease = '\K[^']+" "$REPO_DIR/launcher/build-all.ps1")

  # Only releases with a Windows, Linux or macOS file: console- or phone-only builds are not updates for us.
  local desktop='win(dows|32|64)|linux|appimage|mac|osx|darwin'
  newest=$(gh api "repos/mamesj/fulldex/releases?per_page=20" --jq "[.[] | select((.tag_name | test(\"^(pc-|fulldex-[0-9]|v[0-9])\")) and any(.assets[]; .name | test(\"$desktop\"; \"i\"))) | .tag_name][0]")
  [ -n "$newest" ] && [ "$newest" != "$fulldex_tag" ] && problem "Fulldex $newest released" "We pin \`$fulldex_tag\`. Test \`$newest\` on copies (skill engine-updates), then move the pin in build-all.ps1 and action.yml."
  digest=$(gh api "repos/mamesj/fulldex/releases/tags/$fulldex_tag" --jq '.assets[] | select(.name == "pokemon-ds-wide-pc-windows-x86_64.zip") | .digest')
  if [ -n "$digest" ] && ! grep -qx "Fulldex $digest" "$pins"; then
    sed -i "s|^Fulldex .*|Fulldex $digest|" "$pins"
    CHANGES+=("Fulldex $fulldex_tag re-uploaded upstream: rebuilding with it")
  fi

  # eidos ships as its own release, pinned by tag and SHA-256: a new tag or a re-upload both need testing by hand.
  local eidos_tag action=$REPO_DIR/.github/actions/build-package/action.yml asset pin
  eidos_tag=$(grep -oP "^\s*EIDOS_RELEASE: \"\K[^\"]+" "$action")
  newest=$(gh api "repos/Project-Holon/eidos/releases?per_page=10" --jq '[.[] | select((.prerelease | not) and any(.assets[]; .name | test("^eidos-standalone-.*-windows\\.zip$"))) | .tag_name][0]' || true)
  [ -n "$newest" ] && [ "$newest" != "$eidos_tag" ] && problem "eidos $newest released" "We pin \`$eidos_tag\`. Test \`$newest\` on copies (skill engine-updates), then move \`eidosRelease\` in build-all.ps1 and \`EIDOS_RELEASE\` in action.yml, with their SHA-256 pins."
  for asset in "windows.zip EIDOS_SHA256" "linux-x86_64.AppImage EIDOS_LINUX_SHA256"; do
    pin=$(grep -oP "^\s*${asset#* }: \"\K[0-9a-f]+" "$action")
    digest=$(gh api "repos/Project-Holon/eidos/releases/tags/$eidos_tag" --jq ".assets[] | select(.name == \"eidos-standalone-${eidos_tag#v}-${asset% *}\") | .digest" | sed 's/^sha256://' || true)
    [ -n "$digest" ] && [ "$digest" != "$pin" ] && problem "eidos $eidos_tag re-uploaded" "Its \`${asset% *}\` is now \`$digest\`, and we pin \`$pin\` (${asset#* }), so packages stop at the checksum. Test the new files on copies, then move the SHA-256 pins in build-all.ps1 and action.yml."
  done

  # OpenHome's converter is built from our fork at a release's commit (tools/openhome-bridge/build.ps1).
  local openhome_tag; openhome_tag=$(grep -oP "openHome = '\K[^']+" "$REPO_DIR/tools/openhome-bridge/build.ps1")
  # Upstream's test builds come as prereleases: only a full release counts.
  newest=$(gh api "repos/andrewbenington/OpenHome/releases?per_page=10" --jq '[.[] | select(.prerelease | not) | .tag_name | select(test("^v[0-9]"))][0]')
  [ -n "$newest" ] && [ "$newest" != "$openhome_tag" ] && problem "OpenHome $newest released" "We build the converter from \`$openhome_tag\`. Move \`openHome\` and \`openHomeCommit\` in tools/openhome-bridge/build.ps1 to $newest, rebuild, and rerun the Move Pokemon conversions on save copies."
  return 0
}

sync_fork Gen1Recomp "$OWNER/gen1recomp" bryanthaboi/gen1recomp dev 1
sync_fork Fulldex "$OWNER/pokemon-fulldex" mamesj/fulldex main 1
sync_fork gen4recomp "$OWNER/gen4recomp" sohamb117/gen4recomp main 1
# 3DS emulators: the liaison follows upstream at every run; hails-additions only takes upstream's stable releases.
sync_fork Azahar "$OWNER/azahar" azahar-emu/azahar master release
sync_fork AzaharPlus "$OWNER/AzaharPlus" AzaharPlus/AzaharPlus AzaharPlus release
# 3DSrecomp+Zakuro: Zakuro's hails-additions adds nativemons-recomp, built with the 3dsrecomp its Cargo.lock pins.
# The 3dsrecomp fork is only watched.
sync_fork 3dsrecomp "$OWNER/3dsrecomp" fearkov/3dsrecomp main 0
sync_fork Zakuro "$OWNER/zakuro" fearkov/zakuro main 1
# The save tools' sources: mon-bridge uses PKHeX.Core from NuGet, the OpenHome converter builds from our fork.
sync_fork PKHeX "$OWNER/PKHeX" kwsch/PKHeX master 0
sync_fork OpenHome "$OWNER/OpenHome" andrewbenington/OpenHome main 0

pin_submodule Gen1Recomp engines/gen1recomp "$(cat "$WORK/Gen1Recomp.head")"
pin_submodule Fulldex engines/fulldex "$(cat "$WORK/Fulldex.head")"
pin_gen4recomp "$(cat "$WORK/gen4recomp.head")"
pin_zakuro "$(cat "$WORK/Zakuro.head")"
pin_emulator Azahar "$OWNER/azahar" azahar azahar-nativemons-windows-x64.zip "$(cat "$WORK/Azahar.head")"
pin_emulator Azahar "$OWNER/azahar" azahar azahar-nativemons-linux-x64.AppImage "$(cat "$WORK/Azahar.head")"
pin_emulator AzaharPlus "$OWNER/AzaharPlus" azaharplus azaharplus-nativemons-windows-x64.zip "$(cat "$WORK/AzaharPlus.head")"
pin_emulator AzaharPlus "$OWNER/AzaharPlus" azaharplus azaharplus-nativemons-linux-x64.AppImage "$(cat "$WORK/AzaharPlus.head")"
check_releases

if [ ${#CHANGES[@]} -eq 0 ]; then
  say "Nothing new."
else
  printf '%s\n' "${CHANGES[@]}"
  if [ "$DRY" = 1 ]; then
    git -C "$REPO_DIR" diff HEAD --stat
  else
    git -C "$REPO_DIR" add launcher/build-all.ps1 .github/actions/build-package/action.yml .github/engine-sync/pins.txt launcher-rs/crates/nm-core/src/emu3ds.rs
    # A fork's liaison branch can move with no pin change here: nothing to commit then.
    if ! git -C "$REPO_DIR" diff --cached --quiet; then
      msg="Engine auto-sync with upstream"$'\n\n'"$(printf -- '- %s\n' "${CHANGES[@]}")"
      git -C "$REPO_DIR" -c user.name="$BOT_NAME" -c user.email="$BOT_EMAIL" commit -q -m "$msg"
      git -C "$REPO_DIR" push -q origin HEAD:refs/heads/dev
    fi
  fi
fi
[ $PROBLEMS -eq 0 ] || say "$PROBLEMS problem(s) need a look: see the issues."
