# リリース手順

tvjp のリリースは、GitHub のタグ push をきっかけに GitHub Actions
（`.github/workflows/release.yml`）が deb と manylinux wheel をビルドし、
GitHub Release を作成して、PyPI に wheel を公開する流れで行う。

## 前提（初回設定）

リリースの前に、次の設定が済んでいること。

- GitHub Environment `pypi`（保護ルールなしでよい）
- リポジトリ変数 `PUBLISH_PYPI=true`（リポジトリの Settings →
  Secrets and variables → Actions → Variables）
- PyPI の Trusted Publisher（pending publisher。PyPI 側のプロジェクト設定で、
  このリポジトリの `release.yml` ワークフローと `pypi` Environment を
  指定して登録する）

PyPI への公開は OIDC (Trusted Publishing) で行うため、保存しておく
秘密情報（トークン等）はない。

## バージョンバンプ

1. `Cargo.toml` の `version` を上げる（例：`0.7.1`）。
2. `CHANGELOG.md` の先頭に新しいバージョンの節を追加する
   （`## X.Y.Z (YYYY-MM-DD)` の形式。新しい順）。
   **CHANGELOG.md の編集は行単位の編集のみとすること。正規表現は
   使わないこと。** 過去に正規表現の誤りでファイル末尾の約 1670 行が
   消えた事故がある。
3. `python/check_api.py` の期待バージョンを同じバージョンに直す。
   期待値はハードコードされている。直し忘れると Test ジョブで失敗する
   （0.7.1 のリリースで実際に失敗した）。
4. `Cargo.lock` を再生成する。`cargo update -p tvjp` を実行し、
   差分が tvjp のバージョンだけであることを確認してコミットする。
   再生成を忘れると Build wheel ジョブが `cargo build --locked` で
   失敗する（0.7.1 のリリースで実際に失敗した）。
5. `python/pyproject.toml` の `version` と
   `python/src/tvjp/__init__.py` の `__version__` を同じリリース版の
   バージョンに合わせる（`.dev0` は付けない）。
6. ドキュメントのバージョン記述を新しいバージョンに合わせる。
   README.md / README.en.md の deb ファイル名、
   `python/README.md` のバージョン記述（「PyPI に公開されている X の
   manylinux wheel」や API 使用例の `{"version": "X", ...}`）、
   AGENTS.md / SPEC.md の現状バージョンの記述など、現状のバージョンを
   指す箇所を更新する（0.7.1 のときにコミット ab5defc で行った修正が例）。
   歴史的な記述（CHANGELOG.md の過去の節、過去のリリース時の出来事の
   記録など）は直さないこと。
7. コミットして main に push する。

タグ付きビルドでは、ワークフローがタグからバージョンを上書きするが、
`python/pyproject.toml` 自体もリリース版のバージョンを指すようにする
（手順 5）。
deb のバージョンは `scripts/build-deb.sh` が Cargo.toml から読み、
Debian リビジョン `-1` を付ける（例：`0.7.1-1`）。

## リリース前テスト

タグを打つ前に、自動テストをまとめて実行するスクリプトがある。

```sh
scripts/pre-release-test.sh
```

実行するチェック：`cargo test --workspace --release`（既定 feature と
`--no-default-features` の両方）、
`cargo clippy --workspace --release --all-targets`、
`cargo build -p tvjp --release`、
`python/check_api.py`（ヘッドレス、`--play` なし）。
`--with-play`（`--play-channel` でチャンネル指定可、既定 abema-news）を
付けると実 Chrome でのライブ再生チェックも実行する（Chrome と
ネットワークが必要）。DRM ライトテスト、weston GUI テスト、実機デスク
トップでの確認は手動で行うこと。

## タグを打つ

annotated タグを打って push する。

```sh
git tag -a v0.7.1 -m "tvjp 0.7.1"
git push origin v0.7.1
```

タグは Cargo.toml のバージョンと一致させること（`v` + バージョン）。
ワークフローがタグと Cargo.toml のバージョンが一致するかを検査し、
違うと失敗する。

## release.yml の流れ

タグ push で走る。所要は約 9〜11 分。

1. **Test**：`cargo test --workspace --release`（既定 feature と
   `--no-default-features` の両方）と `python/check_api.py`（ヘッドレス）。
2. **Build deb**：Ubuntu 26.04 ランナーで `scripts/build-deb.sh` を実行し、
   deb を作って検証する（`--diagnostics`、チャンネル数、FFmpeg の SONAME、
   chromedriver 非同梱の確認）。
3. **Build wheel**：manylinux_2_28 コンテナ内で `libtvjp.so` をビルドし、
   cibuildwheel で manylinux wheel を作って auditwheel で検証する。
4. **Create GitHub Release**：deb 2 件（`tvjp_X.Y.Z-1_amd64.deb`、
   `tvjp-debug_X.Y.Z-1_amd64.deb`）+ wheel + `SHA256SUMS` を付けて
   GitHub Release を作成する。リリースノートは CHANGELOG.md の
   該当バージョンの節から抽出する。
5. **Publish wheel to PyPI**：`PUBLISH_PYPI=true` の場合のみ実行する。
   Environment `pypi` で OIDC を使って公開する。

deb は Ubuntu 26.04 ランナーで直接ビルドするため、FFmpeg 8
（`.so.62`）にリンクされる。24.04 対応は未定（対応する場合は
build-deb.sh の Suggests を OS ごとに出し分ける必要がある）。

## 事前確認（dry_run）

タグを打つ前に、workflow_dispatch から `dry_run=true` で実行すると、
ビルドまで行い、GitHub Release の作成と PyPI 公開をしない。
なお、`publish_pypi` 入力は workflow_dispatch 用に定義されているが、
`release` ジョブはタグ参照のときだけ走るため、手動実行では
`publish-pypi` ジョブまで到達せず、PyPI 公開は行われない。
PyPI 公開はタグ push（`PUBLISH_PYPI=true` の場合）で行うこと。

## 検証

リリースが終わったら、次を確認する。

- GitHub Release のページにアセット 4 件（deb 2 件、wheel、SHA256SUMS）が
  揃っていること。
- `SHA256SUMS` をダウンロードし、`sha256sum -c` でアセットと一致する
  ことを確認する。
- PyPI の JSON API（`https://pypi.org/pypi/tvjp/json`）で、新しい
  バージョンが公開され、wheel のファイル名が一致することを確認する。
- PyPI の long_description（`info.description`）に、新しい README の
  内容が反映されていることを確認する。

## 失敗したとき

1. 原因を job ログで調べる。job ログは REST API から取得できる。
   `GET /repos/{owner}/{repo}/actions/jobs/{job_id}/logs` は 302 を返し、
   `Location` の 1 分有効な署名付き URL を即座にたどる（`curl -L`）。
2. 修正を main にコミットする。
3. タグを打ち直す（origin のタグを削除して再作成・push する）か、
   次のパッチバージョンとして出し直す。

```sh
git push origin :refs/tags/v0.7.1   # origin のタグを削除
git tag -a v0.7.1 -m "tvjp 0.7.1"   # 修正コミットに打ち直す
git push origin v0.7.1
```

PyPI は同じバージョンの再アップロードを禁止するため、タグの打ち直しや
再実行は安易にしないこと。タグを打った後に失敗が分かった場合も、
勝手にタグを消さず、どう復旧するか判断すること。

## 過去の失敗（0.7.1、2026-12-25）

0.7.1 のリリースは 2 回失敗した。どちらもバージョンバンプの漏れが原因で、
手順に「`check_api.py` の期待バージョン」と「`Cargo.lock` の再生成」を
含めるきっかけになった。

- 1 回目：`python/check_api.py` の期待バージョンが `0.7.0` のままだった
  ため Test ジョブで失敗。ライブラリは 0.7.1 を正しく報告していた。
- 2 回目：`Cargo.lock` が 0.7.0 のままだったため、Build wheel ジョブの
  `cargo build --locked` が失敗。Test ジョブは `--locked` なしで動くため、
  cargo が lock を黙って更新して通り、気づきにくい。

## 今後の改善案

- `python/check_api.py` が期待バージョンを Cargo.toml から読むようにする。
  そうすれば、バージョンバンプのたびに期待値を直す必要がなくなる。
