# 開発

今は読みの段で、在るのは server（アクセス制御・`/healthz`・代わりの画面・resource-scheduler の読みと控え・画面が読む `/api/board`）と、resource-scheduler の定義から作った呼ぶ側の crate と、芯（製品の名と版・`/api/board` の答えの型）。WebAssembly（wasm）にする画面・ブラウザの試験は、これから足す（足した段で、道具と手順をこの頁に書く）。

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
cargo test --locked              # 呼ぶ先は、試験の中の偽の resource-scheduler（crates/server/tests/common/resource_scheduler.rs）
cargo test --locked -p resource_scheduler_client   # 定義の例から作った、呼ぶ側の crate の試験（既定の命令の外）
ci/gen.sh --check                # 取った定義が digest と合い、定義（model/）から作り直した crate が入れてある物と同じか（下の「呼ぶ先の定義」）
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
| `crates/server/` | server（package `resource-scheduler-view`・binary `resource-scheduler-view-server`）。`src/main.rs` 起こす所（設定を読む・待ち受ける・起きた時の記録の行・止める合図）・`src/config.rs` 設定（待ち受ける所と、聞く先）・`src/guard.rs` アクセス制御（時間切れ・本文の上限も）・`src/errors.rs` 断る答えの形と字・`src/lib.rs` パス（`/healthz`・`/api/board` と、層の重ね方）と CSP・時間切れ・本文の上限の値・`src/board.rs` `/api/board`（resource-scheduler を読んで控える所。控える長さ・今の状態を読み続ける見回り）・`src/upstream.rs` 呼ぶ先を呼ぶ決まり（`Host`・待つ長さ・送り直さない・聞けなかった訳と記録）・`src/upstream/resource_scheduler.rs` resource-scheduler の読む操作 8 つを呼び、芯の型に写す所・`src/web.rs` 代わりの画面を配るパス（`/`・`/app.css`・`/favicon.svg`）・`tests/` server の試験（アクセス制御・`/healthz`・画面の file・`/api/board`。`tests/common/resource_scheduler.rs` は、試験の中で起こす偽の resource-scheduler で、答えは作り物のデータ） |
| `crates/server/web-src/` | 代わりの画面の file（入口の `index.html`・style の `app.css`・tab の印の `favicon.svg`）。server が binary に埋め込む。inline の script・`<style>`・`style` 属性は書かない（CSP が断る） |
| `crates/core/` | 芯（package `resource-scheduler-view-core`）。製品の名（`NAME`）と版（`VERSION`）・画面に出す字（訳の鍵と値。`src/text.rs`）・答えの節ごとの成否（読めた中身か、読めなかった訳。`src/section.rs`）・`/api/board` の答えの型と、load の直近の点の覚え方（`src/board.rs`）。HTTP・時計・file には触れない物だけを置く（今の時刻は、呼ぶ側が渡す）。server が使う（これから足す画面も使う） |
| `crates/resource-scheduler-client/` | resource-scheduler を呼ぶ側の crate（package `resource_scheduler_client`）。`model/` の定義から `ci/gen.sh` が作った物で、**手で直さない**。server が使う |
| `model/` | 呼ぶ先の定義（Smithy）。`resource-scheduler/` は、resource-scheduler の release の tag の `model/model/` から取った物（`ci/gen.sh` が digest で固める）、`smithy-build.json` は呼ぶ側の crate だけを作る設定、`smithy-lock.json` は生成器とその依存の jar の一覧（`ci/gen.sh --lock` が書く）。`build/` は `ci/gen.sh` が作る時の作業の folder（git には入れない） |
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
| `gen.sh` | 定義を呼ぶ先の tag から取り直し（digest で見る）、呼ぶ側の crate（`crates/resource-scheduler-client/`）を作り直す。`--check` は取りに行かずに、入れてある定義を digest で見て、作り直した crate を入れてある物と比べる。`--lock` は `model/smithy-lock.json` を作り直す |
| `upstream.env` | 定義を取った resource-scheduler の版（`RESOURCE_SCHEDULER_VERSION`。tag は `v<版>`）。`gen.sh` が読む |
| `docs-only.sh`・`test-docs-only.sh` | PR が文書（`README.md` と `docs/` の下）だけを変えたかの判じと、その試験 |
| `pull-image.sh`・`test-pull-image.sh` | `Containerfile` の元の image と、release で置いた image を、digest で取る（取り損ねたら、取りだけをやり直す。元の image は、ECR Public が断ったら予備から取る）と、その試験 |
| `check-image.sh`・`check-licenses.sh`・`scan-binary.sh`・`image-contents.txt`・`strings-deny.txt`・`strings-allow.txt` | 出す image に入ってよい物だけが入っているか（中身の一覧・設定・許しの文の一覧・秘密の走査） |
| `smoke-image.sh` | image が空の image の中で起き、`/healthz` に答え、代わりの画面を配り、`/api/board` がつながらない呼ぶ先の訳を節ごとに返し（200）、断るべき物を断り、止める合図で 0 で終わり、起こし直せるか（手元で流す時は、ほかの試しと口が重ならないよう、空いている口を `SMOKE_PORT` で渡す。既定は `18825`） |
| `check-release-version.sh`・`test-check-release-version.sh` | tag の版が、`Cargo.toml` の版と `CHANGELOG.md` の節（`## <版>`）と合うか（release の workflow が使う）と、その試験 |
| `is-newest-release.sh`・`test-is-newest-release.sh` | その tag が、rc でない版のうちいちばん新しいか（`latest` を付けるかの判じ）と、その試験 |
| `check-image-absent.sh`・`test-check-image-absent.sh` | その版の image がまだ registry に無いか（同じ版を 2 度置かない）と、その試験 |
| `push-image.sh`・`test-push-image.sh` | release の image を registry に置く（ghcr.io が「unknown blob」などで断ったら、置くだけをやり直す）と、その試験 |

## CI が流す job

| job | 中身 |
|---|---|
| `changes` | PR が文書だけを変えたかを判じる。文書だけなら、`image`・`advisories` を飛ばす |
| `test` | fmt・clippy・`cargo test --locked`・呼ぶ側の crate の試験（`cargo test --locked -p resource_scheduler_client`）・字の見張り・ci の script の試験 |
| `model` | 取った定義が digest と合い、定義から作り直した crate が入れてある物と同じか（`ci/gen.sh --check`）。Smithy の CLI の zip と生成器の jar は cache に置き、戻した物も毎回 digest と sha1 で見る |
| `image` | arm64 の runner で `Containerfile` から image を作り、`ci/check-image.sh` と `ci/smoke-image.sh` で見る。元の image は `ci/pull-image.sh` で先に取る（ECR Public から。断られたら予備の `mirror.gcr.io` から。Docker Hub からは取らない） |
| `advisories` | cargo-deny で、依存の弱点と license を見る（PR ごとと、週に 1 度） |

release の tag（`v*`）では `release.yml` が image を置き、release を作る（手順は [release を出す](release.md)）。

この本は `docs.yml` が作る。job `docs` が `ci/docs-build.sh` で作り（PR と main では作れるかと、欠けた本で落ちるかを見るだけ）、release の tag と手動の起動では、job `deploy` が GitHub Pages に出す。

## 呼ぶ先の定義

resource-scheduler-view は自分の定義を持たず、resource-scheduler の定義（Smithy）から作った呼ぶ側の crate で読む（server が呼ぶ。これから足す画面は、ブラウザから同じ源の `/api/board` だけを読む）。

- 定義（`model/resource-scheduler/`）は、resource-scheduler の release の tag（版は `ci/upstream.env`。今は `0.4.0`）の `model/model/` の file（`resource-scheduler.smithy`）を、1 byte も変えずに取った物。file ごとの digest は `ci/gen.sh` の `PINS` に固めてあり、`ci/gen.sh --check` は取りに行かずに、入れてある file を digest で見る。固めた file のほかの物が folder に在っても落ちる。
- 生成した crate（`crates/resource-scheduler-client/`）は repo に入れ、**手で直さない**。workspace の member だが、既定の命令（`default-members`）の外で、clippy は掛けない（server の crate が引くと `cargo clippy` も見るので、`ci/gen.sh` が `lib.rs` の頭に `#![allow(clippy::all)]` を足す）。fmt は `ci/gen.sh` が `rust-toolchain.toml` の rustfmt で整えた物を、`cargo fmt --all --check` が見る。試験（定義の例から作った物）は、`cargo test --locked -p resource_scheduler_client` と名指して流す。
- `ci/gen.sh` は、作った crate の `Cargo.toml` の既定の features から TLS の client（`rustls`・`default-https-client`）を外し、`publish = false` を足す（呼ぶのは `http://` だけ。HTTP の client は server が渡す）。
- 生成器の版は `model/smithy-build.json`（Maven の物）と `ci/gen.sh`（Smithy の CLI の `SMITHY_VERSION` と digest）に書く（Smithy の CLI は版と digest を固めて取る・Maven の物は公開から 2 日たった物だけ・jar は `model/smithy-lock.json` の一覧と sha1 で取る）。Smithy の CLI の版は、`model/smithy-build.json` の trait の package の版と同じにする。`ci/gen.sh` が要る物: `curl`（8.1 から）・`unzip`・`jq`・`shasum` か（`sha256sum` と `sha1sum`）・`rustfmt`。Java は要らない（Smithy の CLI が同梱する）。
- 定義の注には、呼ぶ先の文書の字（ほかの道具の名など）が入るので、`model/resource-scheduler/` と、作った crate は、字の見張り（`ci/check-wording.sh`）の外に置く。
- server が呼ぶのは、読む操作 8 つだけ（`GetState`・`GetLines`・`ListPermits`・`ListRuns`・`ListAsks`・`ListNotices`・`GetScope`・`ListHistory`）。生成した client は、答えに無い要る欄を空の字・1970-01-01・0 で埋めるので、server が Key と id の字・時刻・数を確かめ、合わなければ読めない答えとする（`crates/server/src/upstream/resource_scheduler.rs`）。

### 呼ぶ先の版を上げる時

1. `ci/upstream.env` の `RESOURCE_SCHEDULER_VERSION` を替える。
2. その tag の `model/model/` の file の sha256 を取り、`ci/gen.sh` の `PINS` の digest を替える（file が増えた・減った時は、行も合わせる）。
3. `ci/gen.sh` を流す（tag から定義を取り直し、digest を見て、crate を作り直す）。取った定義と作り直した crate を、同じ commit に入れる。
4. `model/smithy-build.json` の Maven の依存か取り先を変えた時（呼ぶ先の生成器の版に合わせる時など）は、`ci/gen.sh --lock` で `model/smithy-lock.json` を作り直し、一緒に commit する。
5. `cargo test --locked` と `cargo test --locked -p resource_scheduler_client` と `ci/gen.sh --check` を流し、PR を出す。答えの形が変わっていれば、芯の型（`crates/core/src/board.rs`）・写す所・偽の resource-scheduler・[画面が読む API](api.md) も同じ PR で直す。
