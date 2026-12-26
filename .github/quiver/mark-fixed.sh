#!/usr/bin/env bash
# Marks the Quiver reports a release fixes. A changelog line names one with <!-- quiver: REPORT-ID -->.
set -uo pipefail
api=https://api.quiverlauncher.com/api/v1
app=nativemons
v=$(tr -d '[:space:]' < VERSION)
tag="v$v"
ids=$(awk -v h="## $v" '$0==h{f=1;next} /^## /{f=0} f' CHANGELOG.md | grep -oE '<!-- *quiver: *[A-Za-z0-9_-]+ *-->' | sed -E 's/<!-- *quiver: *([A-Za-z0-9_-]+) *-->/\1/' | sort -u)

call() { # method path [body] -> sets code, out
  local args=(-s -o resp.json -w '%{http_code}' -X "$1" -H "Authorization: Bearer $QUIVER_TOKEN" -H "Content-Type: application/json")
  [ -n "${3:-}" ] && args+=(-d "$3")
  for _ in 1 2 3 4 5; do
    code=$(curl "${args[@]}" "$api$2" -D headers.txt)
    [ "$code" = 429 ] || [ "$code" = 503 ] || break
    sleep "$(awk 'tolower($1)=="retry-after:"{print int($2)}' headers.txt | tail -1 | grep . || echo 30)"
  done
  out=$(cat resp.json)
}

call POST "/apps/$app/check" "{\"version\":\"$tag\"}"
echo "Asked Quiver to look for $tag: HTTP $code"
[ -n "$ids" ] || { echo "No Quiver reports named in the $v section."; exit 0; }

for id in $ids; do
  for try in 1 2 3 4 5 6; do
    call POST "/developer/apps/$app/feedback/$id/fixed" "{\"version\":\"$tag\"}"
    err=$(jq -r '.error.code // empty' resp.json 2>/dev/null)
    [ "$err" = RELEASE_NOT_FOUND ] || break
    echo "$id: Quiver hasn't seen $tag yet (try $try), waiting"; sleep 60
  done
  if [ "$code" = 200 ]; then
    echo "$id: fixed in $tag (changed: $(jq -r .changed resp.json))"
  else
    echo "::warning::Quiver report $id not marked fixed: HTTP $code $(jq -r '(.error.code // "") + " " + (.error.message // "")' resp.json 2>/dev/null)"
  fi
done
rm -f resp.json headers.txt
