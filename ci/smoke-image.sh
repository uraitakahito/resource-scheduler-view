#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え、外の Host と browser からの書き込みを断り、
# 入口の HTML（/）が CSP の決まりどおりに出て、止める合図で自分から終わり、起こし直しても答えるかを見る。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-resource-scheduler-view で始める（動いている resource-scheduler-view の設定の守りの match（--name resource-scheduler-view など）に当てないため）。
# 手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT で替えられる（既定は smoke-resource-scheduler-view と 18825。
# 動いているサービスの port（8825）とは別の port にする）。
set -euo pipefail

usage='使い方: ci/smoke-image.sh <image>'
image=${1:?$usage}
if [ $# -ne 1 ]; then
  echo "$usage" >&2
  exit 2
fi
name=${SMOKE_NAME:-smoke-resource-scheduler-view}
port=${SMOKE_PORT:-18825}
url=http://127.0.0.1:$port
tmp=${RUNNER_TEMP:-/tmp}

ng() {
  echo "NG: $*" >&2
  exit 1
}
up() {
  for _ in $(seq 1 40); do
    if curl -fsS "$url/healthz"; then return; fi
    sleep 0.5
  done
  return 1
}
# 後片付け: container を消す（落ちた時は、消す前に log を出す）。
cleanup() {
  if docker inspect "$name" >/dev/null 2>&1; then docker logs "$name" || true; fi
  docker rm -f -v "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker run -d --name "$name" -p "127.0.0.1:$port:8825" "$image"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and (.version | length > 0) and (.now | length > 0)' "$tmp/healthz.json" >/dev/null

# アクセス制御: 外の Host は 403・Origin の付いた書く要求は 403・Origin の無い書く要求は 405（resource-scheduler-view は書くパスを持たない）。
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
test "$(code -X POST --data '{}' "$url/")" = 405
# 断る答えは、restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  grep -qix 'x-amzn-errortype: forbidden' < <(tr -d '\r' <"$tmp/forbidden-head.txt")
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done

# 入口: HTML で、CSP が付き（crates/server/src/lib.rs の CSP と同じ字）、script と inline の style が無い。
csp="default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
curl -fsS -D "$tmp/head.txt" -o "$tmp/index.html" "$url/"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/head.txt")
grep -qixF "content-security-policy: $csp" < <(tr -d '\r' <"$tmp/head.txt") || ng "入口の CSP が決まりと違う"
grep -qix 'x-content-type-options: nosniff' < <(tr -d '\r' <"$tmp/head.txt")
grep -qi '<!doctype html>' "$tmp/index.html"
if grep -qiE '<script|<style|style=' "$tmp/index.html"; then
  ng "入口に script か inline の style がある"
fi
grep -qF '<link rel="stylesheet" href="app.css">' "$tmp/index.html" || ng "入口が style の file を指していない"
# 入口が指す file: style と tab の印。
curl -fsS -D "$tmp/css-head.txt" -o /dev/null "$url/app.css"
grep -qi '^content-type: text/css' < <(tr -d '\r' <"$tmp/css-head.txt") || ng "/app.css の型が text/css でない"
curl -fsS -D "$tmp/icon-head.txt" -o /dev/null "$url/favicon.svg"
grep -qix 'content-type: image/svg+xml' < <(tr -d '\r' <"$tmp/icon-head.txt") || ng "/favicon.svg の型が image/svg+xml でない"
test "$(code "$url/no/such")" = 404
# 画面が読む道: 呼ぶ先（resource-scheduler）がつながらなくても 200 で、節ごとに訳を持つ（container の中に、呼ぶ先は居ない）。
curl -fsS -o "$tmp/board.json" "$url/api/board"
jq -e '[.state, .lines, .permits, .runs, .asks, .notices, .auto, .past]
  | all(.state == "failed" and .data.key == "upstream-unreachable")' "$tmp/board.json" >/dev/null ||
  ng "/api/board が、つながらない呼ぶ先の訳を返さない"

# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視し、docker が 10 秒後に SIGKILL で落とす:
# 終わりの code が 137 になる）。起こし直しても答える。
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0 || ng "SIGTERM で 0 で終わらなかった"
docker start "$name"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok"' "$tmp/healthz.json" >/dev/null
# 起きた時の行に、版・待ち受ける所・聞く先が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "resource-scheduler-view .* listen=0.0.0.0:8825 upstream=http://127.0.0.1:8812$" "$logs" || ng "起きた時の行が無い"
grep -q 'signal SIGTERM' "$logs" || ng "SIGTERM を受けた行が無い"
rm -f "$logs"
echo "image は動く: ${image}"
