# 変えたこと

版ごとに、画面と、見せる先（resource-scheduler）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- 骨を置く（AI-138）。画面を配る server（`/healthz`・代わりの画面の file・アクセス制御）と、CI・image・docs。
  - 画面は、作っている途中と書いた代わりの 1 枚（`/`）。見方（時計の輪・時間の帯・奥行きの道）は、これから足す。
  - まだ resource-scheduler を読まない（読む道 `/api/…` は、次の段で足す）。
  - 動かし方: image `ghcr.io/uraitakahito/resource-scheduler-view`・container の名 `resource-scheduler-view`・口 `127.0.0.1:8825`。設定は `RESOURCE_SCHEDULER_VIEW_LISTEN` だけ。
