# 動かす

Apple Container（`container` CLI）で、release の image を動かします。host（resource-scheduler-view を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開きません。

> [!NOTE]
> まだ release は出していません（版は `0.1.0` で、tag はまだ打っていません）。`ghcr.io` に image が無い間は、下の「手元で試す」のとおり、`cargo run` か、手元で build した image で起こします。「起こす」から「戻す」までは、初めの release の後の手順です。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/resource-scheduler-view:latest`（いちばん新しい版。版ごとの名 `ghcr.io/uraitakahito/resource-scheduler-view:v<version>` も在り、release に digest があります。arm64） |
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

- container の中の `127.0.0.1` は container 自身で、host の port には届きません。container で動かす時は、呼ぶ先の container の名で `RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080` と書きます（名で届く時。既定の network では、Apple Container の DNS が domain `box` の名を答えます。domain の付かない名では届きません）。
- resource-scheduler が止まっていても、resource-scheduler-view は起きます（起きる時には聞きません）。`/api/board` は 200 のままで、読めなかった節が訳を持つだけです（[画面が読む API](api.md) の「節の形」）。resource-scheduler が戻れば、控えが切れた時（長くて 60 秒）に読み直します。
- 起きている間は、`/api/board` が読まれていなくても、15 秒ごとに resource-scheduler の今の状態（`GetState`）を読みます（load の直近 60 分を貯めるため）。ほかの操作は、`/api/board` が読まれた時だけ読みます。

## 起こす

初めて作る時の 2 行です。もう `resource-scheduler-view` の container が在る時は打ちません（名と口がぶつかって止まります）。止まっているだけなら下の「止める・起こし直す」の `container start`、版を替えるなら「版を上げる」です。`container system start` の後に打ちます。

```sh
container image pull ghcr.io/uraitakahito/resource-scheduler-view:latest
container run -d --name resource-scheduler-view -p 127.0.0.1:8825:8825 -m 200M -c 1 -e RESOURCE_SCHEDULER_VIEW_UPSTREAM_URL=http://resource-scheduler.box:8080 ghcr.io/uraitakahito/resource-scheduler-view:latest
```

- resource-scheduler より先に起こしてもかまいません（起きる時には聞きません）。

`latest` は、いちばん新しい版（rc でない）を指す名で、版を出すたびに、release の workflow が終わった時に替わります。版を決めて起こすなら、`latest` を `v<version>`（例 `v0.1.0`）に替えて打ちます。起こした版は「確かめる」の 2 の `version` で見ます。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書きます。`-p 8825:8825` と書くと LAN に開きます。

## 止める・起こし直す

```sh
container stop resource-scheduler-view
container start resource-scheduler-view
```

- host を起こし直すと止まったままになります。`container system start` の後に `container start resource-scheduler-view` を打ち、「確かめる」をします。

## 版を上げる

新しい版は、GitHub の [release](https://github.com/uraitakahito/resource-scheduler-view/releases) に出ます。data を持たないので、写しも移行も要りません。止めてから起こすまでの間は、画面が開けません。

1. 今の版を見る: `curl -fsS http://127.0.0.1:8825/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/resource-scheduler-view/blob/main/CHANGELOG.md) の、今の版より後から上げる版までの節を読みます。動かし方（image・設定・container の名・口）が変わる版は、その節に書いてあります。替える物があれば、5 の命令をそれに合わせます。
3. image を取り、digest を見ます:

   ```sh
   container image pull ghcr.io/uraitakahito/resource-scheduler-view:latest
   container image inspect ghcr.io/uraitakahito/resource-scheduler-view:latest | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   上げる版を決めて取るなら、`latest` を `v<version>` に替えます（5 も同じ字にします）。release の digest は、`container image inspect` の `variants` の中の `digest` に出ます（`container image list` に出る digest は、Apple Container が付ける別の値です）。無ければ、起こしません。
4. 止めて消します:

   ```sh
   container stop resource-scheduler-view
   container delete resource-scheduler-view
   ```

5. 新しい版で、「起こす」の `container run` を打ちます（3 で `v<version>` を取ったなら、末尾の `latest` も同じ字に替えます）。
6. 「確かめる」の 1〜5 をします。2 の `version` が上げた版なら、上がっています。
7. 開いたままのブラウザの画面を読み込み直します。

## 戻す

前の版で、「版を上げる」の 3〜7 をします（data を持たないので、戻す物はありません）。3 と 5 の `latest` は戻す先の版 `v<version>` に替えます（`latest` はいちばん新しい版を指すので、前の版になりません）。

## 確かめる

1. `container list` で `resource-scheduler-view` が `running`。
2. `curl -fsS http://127.0.0.1:8825/healthz` が `{"now":"…","status":"ok","version":"<version>","web":"built"}` の中身を返す（`version` が起こした版。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは resource-scheduler-view 自身が生きているかで、resource-scheduler には聞きません。
3. `lsof -nP -iTCP:8825 -sTCP:LISTEN` が `127.0.0.1:8825` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8825/` を開き、題が「resource-scheduler-view」で、[画面](screen.md) が出る。「画面を起こせません」と出る時は、その後ろの訳を読みます（ブラウザが WebAssembly か WebGL2 を使えない、など）。何も出ない時は、`container logs resource-scheduler-view` を読みます。起きた時の行は `resource-scheduler-view <version> listen=0.0.0.0:8825 upstream=http://resource-scheduler.box:8080` です。画面が 403 になる時は、断った要求の行（`refused`）に訳が出ます。
5. `curl -fsS http://127.0.0.1:8825/api/board` が 200 で JSON を返し、`state`・`permits` などの節の `state` が `ready`（resource-scheduler を読めている）。`failed` なら、その節の `data.key` が訳です（`upstream-unreachable` なら、聞く先の設定と、resource-scheduler が起きているかを見ます。記録にも、聞けなかった操作の行が出ます）。答えには本物の様子（メンバーの Key・命令の形）が出るので、写しを公開する所に載せません。

## 決まり

- **出すのは host の `127.0.0.1` だけ**: `-p` には必ず `127.0.0.1:` を書きます（上の「起こす」の注意）。container の中では `0.0.0.0:8825` で待ち受けますが、外へ出すのは host の `127.0.0.1:8825` だけです。
- **公開する写しは、作り物のデータから**: 画面と `/api/board` の答えには、読んだ resource-scheduler の様子が出ます。本・README・PR に載せる答えの例と画面の写しは、作り物のデータから作ります。動かしている resource-scheduler に向けた答えと画面は、本物の様子が出るので、公開する所に載せません。
- **resource-scheduler には読むだけ**: 当てるのは読む操作（`GET`）8 つだけで、書く操作は呼びません。

## 手元で試す

手元で試す時は、port `18825` で起こします（`8825` は、動かしているサービスの port）。

```sh
ci/build-web.sh   # 画面を WebAssembly にして、サーバーが埋め込む置き場（crates/server/web/）に置く
RESOURCE_SCHEDULER_VIEW_LISTEN=127.0.0.1:18825 cargo run --bin resource-scheduler-view-server
```

ブラウザで `http://127.0.0.1:18825/` を開くと、画面が出ます。止めるのは Ctrl-C です。`ci/build-web.sh` を流さずに起こすと、画面の代わりの物が埋め込まれ、ブラウザには「画面を起こせません」の字が出ます。`/healthz` の `web` の欄で、どちらかが分かります（`built` か `placeholder`）。

```sh
curl -s http://127.0.0.1:18825/healthz
# {"now":"…","status":"ok","version":"0.1.0","web":"built"}
```

起きた時の記録の行には、版と待ち受ける所と聞く先が出ます。

```text
resource-scheduler-view 0.1.0 listen=127.0.0.1:18825 upstream=http://127.0.0.1:8812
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
