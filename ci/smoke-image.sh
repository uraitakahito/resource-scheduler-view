#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え（埋め込んだ画面が build した物で）、外の Host と browser からの書き込みを断り、
# 入口の HTML（/ と /lanes・/road）が CSP の決まりどおりに出て、画面の wasm が本物で、画面と一緒に配る物の許しの文が /licenses/ で読めて、
# 止める合図で自分から終わり、起こし直しても答えるかを見る。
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
# 埋め込んだ画面が、build した物か（画面を作らずに build すると、代わりの物が埋め込まれ、ここが placeholder になる。その image は通さない）。
jq -e '.web == "built"' "$tmp/healthz.json" >/dev/null || ng "/healthz の web が built でない（画面が埋め込まれていない image）: $(cat "$tmp/healthz.json")"

# アクセス制御: 外の Host は 403・Origin の付いた書く要求は 403・Origin の無い書く要求は 405（resource-scheduler-view は書くパスを持たない）。
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
test "$(code -X POST --data '{}' "$url/")" = 405
# 手の卓は既定で切: /healthz の hands が off で、手の卓の道も、画面と同じ形の要求を断る（403）。Origin が無ければ 405。
jq -e '.hands == "off"' "$tmp/healthz.json" >/dev/null || ng "/healthz の hands が off でない: $(cat "$tmp/healthz.json")"
test "$(code -X PUT -H "Origin: $url" -H 'x-resource-scheduler-view: hands' -H 'Content-Type: application/json' --data '{"on":false,"by":"member-a","why":"example"}' "$url/api/hands/auto")" = 403
test "$(code -X PUT -H 'x-resource-scheduler-view: hands' -H 'Content-Type: application/json' --data '{"on":false,"by":"member-a","why":"example"}' "$url/api/hands/auto")" = 405
# 断る答えは、restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  grep -qix 'x-amzn-errortype: forbidden' < <(tr -d '\r' <"$tmp/forbidden-head.txt")
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done

# 入口: HTML で、CSP が付き（crates/server/src/lib.rs の CSP と同じ字）、inline の script と style が無い（script は src で読む 1 つだけ）。
csp="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
curl -fsS -D "$tmp/head.txt" -o "$tmp/index.html" "$url/"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/head.txt")
grep -qixF "content-security-policy: $csp" < <(tr -d '\r' <"$tmp/head.txt") || ng "入口の CSP が決まりと違う"
grep -qix 'x-content-type-options: nosniff' < <(tr -d '\r' <"$tmp/head.txt")
grep -qi '<!doctype html>' "$tmp/index.html"
if grep -qiE '<style|style=' "$tmp/index.html"; then
  ng "入口に inline の style がある"
fi
test "$(grep -oiE '<script[^>]*>' "$tmp/index.html")" = '<script type="module" src="boot.js">' || ng "入口の script が、決まった 1 つでない"
grep -qF '<script type="module" src="boot.js"></script>' "$tmp/index.html" || ng "入口に中身のある（inline の）script がある"
grep -qF '<link rel="stylesheet" href="app.css">' "$tmp/index.html" || ng "入口が style の file を指していない"
grep -qF 'href="licenses/resource-scheduler-view-web.third-party.txt"' "$tmp/index.html" || ng "入口が許しの文の一覧を指していない"
# 見方の path（/lanes・/road）も、同じ CSP で同じ HTML を返す。
for view in lanes road; do
  curl -fsS -D "$tmp/$view-head.txt" -o "$tmp/$view.html" "$url/$view"
  cmp -s "$tmp/index.html" "$tmp/$view.html" || ng "/$view が入口と同じ HTML でない"
  grep -qixF "content-security-policy: $csp" < <(tr -d '\r' <"$tmp/$view-head.txt") || ng "/$view の CSP が決まりと違う"
done
# 入口が指す file: style・起こす script・tab の印。
curl -fsS -D "$tmp/css-head.txt" -o /dev/null "$url/app.css"
grep -qi '^content-type: text/css' < <(tr -d '\r' <"$tmp/css-head.txt") || ng "/app.css の型が text/css でない"
curl -fsS -D "$tmp/boot-head.txt" -o /dev/null "$url/boot.js"
grep -qi '^content-type: text/javascript' < <(tr -d '\r' <"$tmp/boot-head.txt") || ng "/boot.js の型が text/javascript でない"
curl -fsS -D "$tmp/icon-head.txt" -o /dev/null "$url/favicon.svg"
grep -qix 'content-type: image/svg+xml' < <(tr -d '\r' <"$tmp/icon-head.txt") || ng "/favicon.svg の型が image/svg+xml でない"
test "$(code "$url/no/such")" = 404
# 画面の wasm: 型が application/wasm で、頭の 4 byte が wasm の印（\0asm）で、10 KB より大きい（代わりの物は 100 byte ほど）。
curl -fsS -D "$tmp/wasm-head.txt" -o "$tmp/screen_bg.wasm" "$url/screen_bg.wasm"
grep -qix 'content-type: application/wasm' < <(tr -d '\r' <"$tmp/wasm-head.txt") || ng "/screen_bg.wasm の型が application/wasm でない"
magic=$(head -c 4 "$tmp/screen_bg.wasm" | od -An -tx1 | tr -d ' \n')
test "$magic" = 0061736d || ng "/screen_bg.wasm の頭が wasm の印でない（${magic}）"
size=$(wc -c <"$tmp/screen_bg.wasm" | tr -d ' ')
test "$size" -gt 10240 || ng "/screen_bg.wasm が小さい（${size} byte。10 KB より大きいはず）"
# wasm を読む JavaScript: JavaScript の型で、代わりの物の字が無い。
curl -fsS -D "$tmp/js-head.txt" -o "$tmp/screen.js" "$url/screen.js"
grep -qi '^content-type: text/javascript' < <(tr -d '\r' <"$tmp/js-head.txt") || ng "/screen.js の型が text/javascript でない"
if grep -qF 'ci/build-web.sh' "$tmp/screen.js"; then
  ng "/screen.js が代わりの物"
fi
# 画面と一緒に配る物の許しの文（/licenses/<名>）: 画面の crate の一覧は text で、Rust の std の HTML は、画面より狭い CSP で返る。
# 決めた名のほか（server だけの一覧・musl の文・path の形）は 404。
licenses_csp="default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
curl -fsS -D "$tmp/lic-head.txt" -o "$tmp/web.third-party.txt" "$url/licenses/resource-scheduler-view-web.third-party.txt"
grep -qix 'content-type: text/plain; charset=utf-8' < <(tr -d '\r' <"$tmp/lic-head.txt") || ng "/licenses/resource-scheduler-view-web.third-party.txt の型が text/plain でない"
test "$(head -n 1 "$tmp/web.third-party.txt")" = "Third-party licenses" || ng "/licenses/resource-scheduler-view-web.third-party.txt の頭の行が違う"
grep -q '^  - web-sys' "$tmp/web.third-party.txt" || ng "/licenses/resource-scheduler-view-web.third-party.txt に画面の crate（web-sys）が無い"
curl -fsS -D "$tmp/std-head.txt" -o /dev/null "$url/licenses/rust-std-COPYRIGHT.html"
grep -qi '^content-type: text/html' < <(tr -d '\r' <"$tmp/std-head.txt") || ng "/licenses/rust-std-COPYRIGHT.html の型が text/html でない"
grep -qixF "content-security-policy: $licenses_csp" < <(tr -d '\r' <"$tmp/std-head.txt") || ng "/licenses/rust-std-COPYRIGHT.html の CSP が違う"
for lic in resource-scheduler-view-server.third-party.txt musl-COPYRIGHT ..%2Fresource-scheduler-view-server; do
  test "$(code "$url/licenses/$lic")" = 404 || ng "/licenses/$lic が 404 でない"
done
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
jq -e '.status == "ok" and .web == "built"' "$tmp/healthz.json" >/dev/null
# 起きた時の行に、バージョン・待ち受ける所・聞く先・手の卓の入り切り（既定は切）が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "resource-scheduler-view .* listen=0.0.0.0:8825 upstream=http://127.0.0.1:8812 hands=off$" "$logs" || ng "起きた時の行が無い"
grep -q 'signal SIGTERM' "$logs" || ng "SIGTERM を受けた行が無い"
rm -f "$logs"
echo "image は動く: ${image}"
