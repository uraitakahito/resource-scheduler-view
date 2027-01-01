# 開発

今は骨の段で、在るのは server（アクセス制御・`/healthz`・代わりの画面）と、製品の名と版だけ。resource-scheduler を読む所・その定義と呼ぶ側の crate・WebAssembly（wasm）にする画面・ブラウザの試験は、これから足す（足した段で、道具と手順をこの頁に書く）。

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。版は `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、その版が入って使われる。

Rust の版を上げる時は、`Containerfile` の build の段の image（`rust:<版>-alpine`）の tag と digest も一緒に替える。この image は、Docker Hub でなく ECR Public（`public.ecr.aws/docker/library/rust`。Docker の公式の image の写し）から取る。digest は `docker buildx imagetools inspect public.ecr.aws/docker/library/rust:<版>-alpine` の `Digest`。CI と release は、ECR Public が送り元の IP の月の上限（login 無しで 500 GB。GitHub の runner は IP を共用する）で断った時と、取り直しを使い切った時に、同じ digest を予備の `mirror.gcr.io/library/rust`（Google の、Docker Hub の公式の image の写し）から取って build する（`ci/pull-image.sh --build-args`）。予備は写し（cache）で、古い digest やまだ写していない digest を持たないことがあるので、替えたら `docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest>` が同じ digest を返すかも見る。

CI と image の build が使う道具は、release の binary を版と checksum で固定して置く。上げる時は、版と checksum を一緒に替える。

| 道具 | 使う所 | 替える所 |
|---|---|---|
| cargo-deny | CI の job `advisories` | `.github/workflows/ci.yml` の `CARGO_DENY_VERSION` と `CARGO_DENY_SHA256`（checksum は、[cargo-deny の release](https://github.com/EmbarkStudios/cargo-deny/releases) に付いている `…-x86_64-unknown-linux-musl.tar.gz.sha256` の値） |
| gitleaks | CI の job `image` と release の `check`（秘密の走査） | `.github/workflows/ci.yml` と `.github/workflows/release.yml` の `GITLEAKS_VERSION` と `GITLEAKS_SHA256`（2 つの file を同じ値にする。checksum は linux arm64 の file の物） |
| mdbook | `docs.yml` の job `docs` | `.github/workflows/docs.yml` の `MDBOOK_VERSION` と `MDBOOK_SHA256`（checksum は linux x86_64 の file の物） |
| cargo-about | `Containerfile` の build の段（許しの文の一覧） | `Containerfile` の版と、arch ごとの 2 つの digest（release の `*.sha256` の字） |

依存の crate は、公開から 2 日たっていない版を新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にある版は、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
ci/check-wording.sh              # repo の字に、1 台の環境や人の手元を指す言い方と、コンピューターを指す「機械」と、ほかの道具の名が無いか
ci/test-check-wording.sh         # 上の見張りが、悪い例を当てるか
ci/test-docs-only.sh             # PR が文書だけを変えたかの判じ（ci/docs-only.sh。CI の job changes が使う）の試験
ci/test-docs-build.sh --with-mdbook   # 本の作りの検査（ci/docs-build.sh）の試験（偽の mdbook と、本物の mdbook で欠けた本の写し）
ci/test-pull-image.sh            # image の取りのやり直し（ci/pull-image.sh）の試験（偽の docker で打つ）
ci/test-push-image.sh            # release の image の置きのやり直し（ci/push-image.sh）の試験（偽の docker で打つ）
ci/test-check-release-version.sh # release の tag と版・CHANGELOG.md の節の突き合わせ（ci/check-release-version.sh）の試験
ci/test-check-image-absent.sh    # 同じ tag の image が無いかの確かめ（ci/check-image-absent.sh）の試験（偽の docker で打つ）
ci/test-is-newest-release.sh     # release が名 latest も付けるかの判じ（ci/is-newest-release.sh）の試験
cargo deny --workspace check advisories licenses   # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
ci/docs-build.sh                 # この本を作る（mdbook build docs。ERROR・WARN の行が出たら落とす）
shellcheck ci/*.sh               # ci/ の script の書き方
```

手元で起こして見る時の命令は、[動かす](run.md) の「手元で試す」にある。

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `resource-scheduler-view`・binary `resource-scheduler-view-server`）。`src/main.rs` 起こす所（設定を読む・待ち受ける・起きた時の記録の行・止める合図）・`src/config.rs` 設定・`src/guard.rs` アクセス制御（時間切れ・本文の上限も）・`src/errors.rs` 断る答えの形と字・`src/lib.rs` パス（`/healthz` と、層の重ね方）と CSP・時間切れ・本文の上限の値・`src/web.rs` 代わりの画面を配るパス（`/`・`/app.css`・`/favicon.svg`）・`tests/` server の試験（アクセス制御・`/healthz`・画面の file） |
| `crates/server/web-src/` | 代わりの画面の file（入口の `index.html`・style の `app.css`・tab の印の `favicon.svg`）。server が binary に埋め込む。inline の script・`<style>`・`style` 属性は書かない（CSP が断る） |
| `crates/core/` | 芯（package `resource-scheduler-view-core`）。今は、製品の名（`NAME`）と版（`VERSION`）だけ。HTTP・時計・file には触れない物だけを置く。server が使う（これから足す画面も使う） |
| `ci/` | CI と手元で流す script（下の表） |
| `licenses/` | image の `/licenses` に写す、手で書いた許しの文（static に入る musl libc の `musl-COPYRIGHT` と、LICENSE の file も authors も持たない crate の著作権の行の `third-party-holders.txt`） |
| `about.toml`・`about.hbs` | 第三者の crate の許しの文の一覧を作る cargo-about の設定と形 |
| `deny.toml` | cargo-deny の設定（見る target・許す license）。許す license を足す時は、`about.toml` の `accepted` にも同じ並びで足す |
| `Containerfile`・`.dockerignore` | image の作り方と、build の中に入れる物（[release を出す](release.md) の「image に入る物」） |
| `docs/` | この本（mdBook） |

版は、root の `Cargo.toml` の `[workspace.package]` の `version` だけに書く（上げ方は [release を出す](release.md)）。

## ci/ の script

| file | 中身 |
|---|---|
| `check-wording.sh`・`test-check-wording.sh` | 字の見張りと、その試験 |
| `docs-build.sh`・`test-docs-build.sh` | この本を `mdbook build docs` で作り、ERROR・WARN の行が出たら落とす（mdbook は `\{{#include …}}` の先が無くても exit 0 で終わる。SUMMARY.md の章の file が無い時は、`book.toml` の `create-missing = false` で mdbook が落ちる）と、その試験 |
| `docs-only.sh`・`test-docs-only.sh` | PR が文書（`README.md` と `docs/` の下）だけを変えたかの判じと、その試験 |
| `pull-image.sh`・`test-pull-image.sh` | `Containerfile` の元の image と、release で置いた image を、digest で取る（取り損ねたら、取りだけをやり直す。元の image は、ECR Public が断ったら予備から取る）と、その試験 |
| `check-image.sh`・`check-licenses.sh`・`scan-binary.sh`・`image-contents.txt`・`strings-deny.txt`・`strings-allow.txt` | 出す image に入ってよい物だけが入っているか（中身の一覧・設定・許しの文の一覧・秘密の走査） |
| `smoke-image.sh` | image が空の image の中で起き、`/healthz` に答え、代わりの画面を配り、断るべき物を断り、止める合図で 0 で終わり、起こし直せるか（手元で流す時は、ほかの試しと口が重ならないよう、空いている口を `SMOKE_PORT` で渡す。既定は `18825`） |
| `check-release-version.sh`・`test-check-release-version.sh` | tag の版が、`Cargo.toml` の版と `CHANGELOG.md` の節（`## <版>`）と合うか（release の workflow が使う）と、その試験 |
| `is-newest-release.sh`・`test-is-newest-release.sh` | その tag が、rc でない版のうちいちばん新しいか（`latest` を付けるかの判じ）と、その試験 |
| `check-image-absent.sh`・`test-check-image-absent.sh` | その版の image がまだ registry に無いか（同じ版を 2 度置かない）と、その試験 |
| `push-image.sh`・`test-push-image.sh` | release の image を registry に置く（ghcr.io が「unknown blob」などで断ったら、置くだけをやり直す）と、その試験 |

## CI が流す job

| job | 中身 |
|---|---|
| `changes` | PR が文書だけを変えたかを判じる。文書だけなら、`image`・`advisories` を飛ばす |
| `test` | fmt・clippy・`cargo test --locked`・字の見張り・ci の script の試験 |
| `image` | arm64 の runner で `Containerfile` から image を作り、`ci/check-image.sh` と `ci/smoke-image.sh` で見る。元の image は `ci/pull-image.sh` で先に取る（ECR Public から。断られたら予備の `mirror.gcr.io` から。Docker Hub からは取らない） |
| `advisories` | cargo-deny で、依存の弱点と license を見る（PR ごとと、週に 1 度） |

release の tag（`v*`）では `release.yml` が image を置き、release を作る（手順は [release を出す](release.md)）。

この本は `docs.yml` が作る。job `docs` が `ci/docs-build.sh` で作り（PR と main では作れるかと、欠けた本で落ちるかを見るだけ）、release の tag と手動の起動では、job `deploy` が GitHub Pages に出す。
