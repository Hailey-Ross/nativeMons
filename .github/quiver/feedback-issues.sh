#!/usr/bin/env bash
# Opens an issue for each new problem report on Quiver, and closes it once the report is marked fixed.
set -euo pipefail
api=https://api.quiverlauncher.com/api/v1
app=nativemons
page=https://quiverlauncher.com/apps/$app
get() { curl -sf -H "Authorization: Bearer $QUIVER_TOKEN" "$api$1"; }

get /me > me.json || { echo "::error::Quiver token check failed"; exit 1; }
echo "Quiver token works: $(jq -c 'keys' me.json)"

: > reports.json; cursor=""
while :; do
  q="limit=100"; [ -n "$cursor" ] && q="$q&cursor=$cursor"
  get "/developer/apps/$app/feedback?$q" > feed.json
  jq -c '.items[] | select(.removed | not) | .report' feed.json >> reports.json
  [ "$(jq -r .more feed.json)" = true ] || break
  cursor=$(jq -r '.cursor // empty | @uri' feed.json)
done
echo "Quiver reports shown: $(wc -l < reports.json)"

gh label create quiver --color 1f6feb --description "Feedback from Quiver Launcher players" 2>/dev/null || true
gh issue list --label quiver --state all --limit 1000 --json number,state,body \
  | jq -c '.[] | {number, state, id: (try ((.body // "") | capture("<!-- quiver-report: (?<id>[A-Za-z0-9_-]+) -->").id) catch null)} | select(.id)' > issues.json

jq -s 'group_by(.id) | map(last)[]' -c reports.json | while read -r r; do
  id=$(jq -r .id <<<"$r")
  tier=$(jq -r '.tier // .result' <<<"$r")
  have=$(jq -c --arg id "$id" 'select(.id == $id)' issues.json | head -1)
  fixed=$(jq -r '.fixed.version // empty' <<<"$r")
  if [ -n "$have" ]; then
    n=$(jq -r .number <<<"$have")
    if [ -n "$fixed" ] && [ "$(jq -r .state <<<"$have")" = OPEN ]; then
      gh issue close "$n" --comment "Marked fixed in $fixed on Quiver."
    fi
    continue
  fi
  [ "$tier" = runs ] && continue
  [ -n "$fixed" ] && continue
  case "$tier" in minor) label="Runs well, minor issues";; major) label="Runs poorly, major issues";; broken) label="Doesn't run";; *) label="Issues";; esac
  where=$(jq -r '[.platform, .version] | map(select(. != null and . != "")) | join(", ")' <<<"$r")
  when=$(jq -r '.createdAt | (if . > 100000000000 then . / 1000 else . end) | floor | todate[0:10]' <<<"$r")
  {
    echo "**$label**${where:+ ($where)}, reported on [Quiver]($page) on $when by $(jq -r .author <<<"$r" | sed 's/@/@\xe2\x80\x8b/g')."
    echo
    jq -r '.body' <<<"$r" | head -c 6000 | sed 's/@/@\xe2\x80\x8b/g; s/^/> /'
    echo
    echo "<!-- quiver-report: $id -->"
    echo "_To mark it fixed on Quiver, end the fix's CHANGELOG line with \`<!-- quiver: $id -->\`._"
  } > body.md
  gh issue create --title "Quiver: $label${where:+ ($where)}" --label quiver --body-file body.md
done
rm -f me.json reports.json feed.json issues.json body.md
