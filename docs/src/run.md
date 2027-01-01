# 動かす

Apple Container（`container` CLI）で、release の image を動かします。host（resource-scheduler-view を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開きません。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/resource-scheduler-view:latest`（いちばん新しいバージョン。バージョンごとの名 `ghcr.io/uraitakahito/resource-scheduler-view:v<version>` も在り、release に digest があります。arm64） |
| container | `resource-scheduler-view`（`127.0.0.1:8825` → 中の 8825。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8825/`（画面） |
| 読む先 | resource-scheduler の API（読むだけ。container からは `http://resource-scheduler.box:8080`） |
| data | 無い（DB も volume も持たない。鍵も token も持たない。resource-scheduler から読んだ答えと load の直近 60 分を memory に控えるだけで、止めれば消える） |
| 記録 | `container logs resource-scheduler-view`（起きた時の行・止める合図・断った要求の行・resource-scheduler に聞けなかった時の行） |

## 設定

設定は環境変数 2 つです。起きる時に 1 度読みます。形が違う・待ち受けられないなら、訳を出して起きません。空の値は、書かないのと同じです。

| 名 | 中身 | 既定 |
|---|---|---|
| `RESOURCE_SCHEDULER_VIEW_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行に出る | `127.0.0.1:8825`（image の中では `0.0.0.0:8825`。image の既定のままでよい） |
| `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL` | resource-scheduler の API の聞く先。`http://<host>:<port>` の形（host は英数字と `.`・`-`、port は 1〜65535。後ろの `/` 1 つは受ける。パス・`https://`・利用者の名は受けない）。形が違えば、名と字を添えた訳を出して起きない。server だけが読む先で、読むだけ（`Host: 127.0.0.1` で送る） | `http://127.0.0.1:8812`（container の外で動かす時だけ届く） |
| `RESOURCE_SCHEDULER_VIEW_HANDS` | 手の卓（resource-scheduler へ書く 3 つの操作）を入れるか。`on` で入れ、`off`・空・無しは切。ほかの値では起きない。下の「手の卓」を読んでから入れる | `off` |

- container の中の `127.0.0.1` は container 自身で、host の port には届きません。container で動かす時は、呼ぶ先の container の名で `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080` と書きます（名で届く時。既定の network では、Apple Container の DNS が domain `box` の名を答えます。domain の付かない名では届きません）。
- resource-scheduler が止まっていても、resource-scheduler-view は起きます（起きる時には聞きません）。`/api/board` は 200 のままで、読めなかった節が訳を持つだけです（[画面が読む API](api.md) の「節の形」）。resource-scheduler が戻れば、控えが切れた時（長くて 60 秒）に読み直します。
- 起きている間は、`/api/board` が読まれていなくても、15 秒ごとに resource-scheduler の今の状態（`GetState`）を読みます（load の直近 60 分を貯めるため）。ほかの操作は、`/api/board` が読まれた時だけ読みます。

## 起こす

初めて作る時の 2 行です。もう `resource-scheduler-view` の container が在る時は打ちません（名と口がぶつかって止まります）。止まっているだけなら下の「止める・起こし直す」の `container start`、バージョンを替えるなら「バージョンを上げる」です。`container system start` の後に打ちます。

```sh
container image pull ghcr.io/uraitakahito/resource-scheduler-view:latest
container run -d --name resource-scheduler-view -p 127.0.0.1:8825:8825 -m 200M -c 1 -e RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080 ghcr.io/uraitakahito/resource-scheduler-view:latest
```

- resource-scheduler より先に起こしてもかまいません（起きる時には聞きません）。

`latest` は、いちばん新しいバージョン（rc でない）を指す名で、バージョンを出すたびに、release の workflow が終わった時に替わります。バージョンを決めて起こすなら、`latest` を `v<version>`（例 `v0.2.0`）に替えて打ちます。起こしたバージョンは「確かめる」の 2 の `version` で見ます。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書きます。`-p 8825:8825` と書くと LAN に開きます。

## 止める・起こし直す

```sh
container stop resource-scheduler-view
container start resource-scheduler-view
```

- host を起こし直すと止まったままになります。`container system start` の後に `container start resource-scheduler-view` を打ち、「確かめる」をします。

<!-- 前の見出し「版を上げる」へのリンク（出した release の文と、roster の設定に取り込んだ写しに在る）の着く所。消さない。 -->
<div id="版を上げる"></div>

## バージョンを上げる

新しいバージョンは、GitHub の [release](https://github.com/uraitakahito/resource-scheduler-view/releases) に出ます。data を持たないので、写しも移行も要りません。止めてから起こすまでの間は、画面が開けません。

1. 今のバージョンを見る: `curl -fsS http://127.0.0.1:8825/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/resource-scheduler-view/blob/main/CHANGELOG.md) の、今のバージョンより後から上げるバージョンまでの節を読みます。動かし方（image・設定・container の名・口）が変わるバージョンは、その節に書いてあります。替える物があれば、5 の命令をそれに合わせます。
3. image を取り、digest を見ます:

   ```sh
   container image pull ghcr.io/uraitakahito/resource-scheduler-view:latest
   container image inspect ghcr.io/uraitakahito/resource-scheduler-view:latest | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   上げるバージョンを決めて取るなら、`latest` を `v<version>` に替えます（5 も同じ字にします）。release の digest は、`container image inspect` の `variants` の中の `digest` に出ます（`container image list` に出る digest は、Apple Container が付ける別の値です）。無ければ、起こしません。
4. 止めて消します:

   ```sh
   container stop resource-scheduler-view
   container delete resource-scheduler-view
   ```

5. 新しいバージョンで、「起こす」の `container run` を打ちます（3 で `v<version>` を取ったなら、末尾の `latest` も同じ字に替えます）。
6. 「確かめる」の 1〜5 をします。2 の `version` が上げたバージョンなら、上がっています。
7. 開いたままのブラウザの画面を読み込み直します。

## 戻す

前のバージョンで、「バージョンを上げる」の 3〜7 をします（data を持たないので、戻す物はありません）。3 と 5 の `latest` は戻す先のバージョン `v<version>` に替えます（`latest` はいちばん新しいバージョンを指すので、前のバージョンになりません）。

## 確かめる

1. `container list` で `resource-scheduler-view` が `running`。
2. `curl -fsS http://127.0.0.1:8825/healthz` が `{"hands":"off","now":"…","status":"ok","version":"<version>","web":"built"}` の中身を返す（`version` が起こしたバージョン。`hands` は手の卓の入り切りで、入れていなければ `off`。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは resource-scheduler-view 自身が生きているかで、resource-scheduler には聞きません。
3. `lsof -nP -iTCP:8825 -sTCP:LISTEN` が `127.0.0.1:8825` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8825/` を開き、題が「resource-scheduler-view」で、[画面](screen.md) が出る。「画面を起こせません」と出る時は、その後ろの訳を読みます（ブラウザが WebAssembly か WebGL2 を使えない、など）。何も出ない時は、`container logs resource-scheduler-view` を読みます。起きた時の行は `resource-scheduler-view <version> listen=0.0.0.0:8825 upstream=http://resource-scheduler.box:8080 hands=off` です。画面が 403 になる時は、断った要求の行（`refused`）に訳が出ます。
5. `curl -fsS http://127.0.0.1:8825/api/board` が 200 で JSON を返し、`state`・`permits` などの節の `state` が `ready`（resource-scheduler を読めている）。`failed` なら、その節の `data.key` が訳です（`upstream-unreachable` なら、聞く先の設定と、resource-scheduler が起きているかを見ます。記録にも、聞けなかった操作の行が出ます）。答えには本物の様子（メンバーの Key・命令の形）が出るので、写しを公開する所に載せません。

## 決まり

- **出すのは host の `127.0.0.1` だけ**: `-p` には必ず `127.0.0.1:` を書きます（上の「起こす」の注意）。container の中では `0.0.0.0:8825` で待ち受けますが、外へ出すのは host の `127.0.0.1:8825` だけです。
- **公開する写しは、作り物のデータから**: 画面と `/api/board` の答えには、読んだ resource-scheduler の様子が出ます。本・README・PR に載せる答えの例と画面の写しは、作り物のデータから作ります。動かしている resource-scheduler に向けた答えと画面は、本物の様子が出るので、公開する所に載せません。
- **resource-scheduler には読むだけ（既定）**: 当てるのは読む操作（`GET`）8 つだけで、書く操作は呼びません。書く操作 3 つを呼ぶのは、下の「手の卓」を入れて起こした時だけです。

## 手の卓

画面から resource-scheduler へ書く操作を押すための卓です。**既定は切**で、切の画面は見るだけです（押す物を出さず、下の帯に「この画面は見るだけです」と出します。書く要求は全て断ります）。

入れるには、設定 `RESOURCE_SCHEDULER_VIEW_HANDS=on` を足して起こします（`container run` なら `-e RESOURCE_SCHEDULER_VIEW_HANDS=on`）。起きた時の記録の行と `/healthz` の `hands` が `on` になります。

押せるのは 3 つだけです。

| 押す物 | する事 |
|---|---|
| 自動を止める・自動を戻す | resource-scheduler の自動の割り当ての入り切り |
| 範囲を置く | 自動の範囲（割り当ててよい種・長さの上限・回数の上限・30 分の回数の上限・割り当てる load の線・聞き直しの間隔の上限・受け持ちの判じを待つ長さ） |
| 受け取る | 知らせを 1 つ、受け取った事にする |

- 押す前に、名と訳を書きます（空なら送りません）。名は resource-scheduler の記録に `view:<名>` で残り、訳は resource-scheduler-view の記録（`container logs resource-scheduler-view` の `hands pressed` の行）に残ります。
- resource-scheduler が断った時（値が線の外・手の道の間 など）は、その訳をそのまま卓に出します。
- 割り当てを置く・消す、線の値を替える、手の道への切り替えは、卓からはできません。

### 守りと、残る穴

入れる前に読みます。守りは、[画面が読む API](api.md) の「手の卓」の「受ける条件」のとおりです（host の中から・この画面が送った形の要求だけを受けます）。それでも、次の穴は残ります。

- **ブラウザでこの画面を開ける人は、誰でも押せます。**利用者を確かめる仕組み（login）は持ちません。名は、押す人が自分で書く字です。
- **ブラウザを外から操る道具（CDP・拡張など）で、この画面を開いたブラウザを操れば押せます。**人が押したのと見分けられません。
- host の中の program は、条件の揃った要求（`Origin` と header を自分で付けた要求）を作れば送れます。shell から打つ命令を見張る仕組みが在っても、script の中から送る要求までは止まりません。
- 出すのは host の `127.0.0.1` だけ、の決まり（上の「決まり」）が崩れると（`-p 8825:8825` で LAN に開く など）、`Host` の見方だけでは守れません。

入れたままにせず、要る間だけ入れて、済んだら設定を外して起こし直すのを勧めます。

### 入れた後の確かめ

1. `curl -fsS http://127.0.0.1:8825/healthz` の `hands` が `on`。
2. 画面の下の帯に「手の卓」が出て、範囲の欄に今の値が入っている。
3. 名と訳を書き、範囲を**今の値のまま**「範囲を置く」で 1 度置く。「送りました」と出て、横の一覧の「自動の割り当て」が替わらず、resource-scheduler の記録に `view:<名>` が残る。
4. `container logs resource-scheduler-view` に、`hands pressed` の行（操作・名・訳・中身）と、結果の `hands` の行（操作・名・`result="ok"`）が出る。

### 切に戻す

設定を外して（か `off` にして）起こし直します。卓から替えた自動の入り切りと範囲は resource-scheduler に残るので、戻すなら resource-scheduler の側で置き直します。

## 手元で試す

手元で試す時は、port `18825` で起こします（`8825` は、動かしているサービスの port）。

```sh
ci/build-web.sh   # 画面を WebAssembly にして、サーバーが埋め込む置き場（crates/server/web/）に置く
RESOURCE_SCHEDULER_VIEW_LISTEN=127.0.0.1:18825 cargo run --bin resource-scheduler-view-server
```

ブラウザで `http://127.0.0.1:18825/` を開くと、画面が出ます。止めるのは Ctrl-C です。`ci/build-web.sh` を流さずに起こすと、画面の代わりの物が埋め込まれ、ブラウザには「画面を起こせません」の字が出ます。`/healthz` の `web` の欄で、どちらかが分かります（`built` か `placeholder`）。

```sh
curl -s http://127.0.0.1:18825/healthz
# {"hands":"off","now":"…","status":"ok","version":"0.2.0","web":"built"}
```

起きた時の記録の行には、バージョンと待ち受ける所と聞く先と手の卓の入り切りが出ます。

```text
resource-scheduler-view 0.2.0 listen=127.0.0.1:18825 upstream=http://127.0.0.1:8812 hands=off
```

聞く先を書かなければ、既定の `http://127.0.0.1:8812` の resource-scheduler を読みます（読むだけ）。そこに resource-scheduler が居なければ、`/api/board` の節が訳（`upstream-unreachable`）を持ちます。

```sh
curl -s http://127.0.0.1:18825/api/board
# {"asOf":…,"state":{"state":"ready","data":{…}},"load":[…],"lines":{…},…}
```

本物の様子を出さずに画面を見る時は、作り物の上流（`e2e/stub.mjs`。Node が要ります）を起こし、そこに向けます（公開する写しも、ここから撮ります）。

```sh
STUB_LISTEN=127.0.0.1:18812 node e2e/stub.mjs   # 別の terminal で
RESOURCE_SCHEDULER_VIEW_LISTEN=127.0.0.1:18825 RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://127.0.0.1:18812 cargo run --bin resource-scheduler-view-server
```

image で試す時は、手元で `Containerfile` から作り、release の image の代わりに、その名で起こします（container の名と host の port も、動かしている物と分けます）。

```sh
container build -t resource-scheduler-view:dev -f Containerfile .
container run -d --name resource-scheduler-view-dev -p 127.0.0.1:18825:8825 -m 200M -c 1 -e RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080 resource-scheduler-view:dev
```

- 手元で作った image は、手元だけで使います。registry には置きません（出すのは release の workflow だけ。[release を出す](release.md)）。
- 試し終えたら、`container stop resource-scheduler-view-dev` と `container delete resource-scheduler-view-dev` で片付けます。
