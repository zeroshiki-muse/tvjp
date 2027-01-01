# TVJP — Television Viewer for Japanese Programs

このファイルは開発者向けの詳細仕様書 (SPEC) です。エンドユーザー向けの簡易な説明は README.md を参照してください。

RTL-SDR + gr-isdbt-jp (rx1seg) で受信したワンセグ放送をリアルタイムで表示するアプリ。
受信部と再生部は分離されており、再生部は MPEG-TS を入力として受け取るだけ
なので、ワンセグでも (将来の) フルセグでも同じものが使える。
さらに、実 Google Chrome (selenium-chrome バックエンド) で、
インターネットTV・ライブ配信 (Rチャンネル、TVer ライブ、ABEMA、YouTube Live、
NHK ONE (NHK G / NHK E)、TBS FREE、ニコニコ生放送、Twitch) も同じ画面で
見られる。CEF (Chromium Embedded Framework) の組み込み Web ビューと
Servo はフォールバックとしてコードは残してあるが、既定のビルドでは
コンパイルされない (Cargo の `cef` / `servo` feature で opt-in。
下記「Webチャンネル」参照)。

## 動作環境

- Ubuntu 26.04 (検証環境): ワンセグ視聴には RTL-SDR ドングル、FFmpeg、gr-isdbt-jp 1.1 以降が必要。FFmpeg / rx1seg がなくても tvjp 自体は起動し、Web チャンネルは視聴できる (ワンセグのみ利用不可。詳細は下記「ワンセグ再生部 (libtvjp_oneseg.so)」参照)
- Web チャンネルにはブラウザ (Google Chrome または chromium-browser)
  と chromedriver が必要 (selenium-chrome バックエンド。Google Chrome
  の Widevine CDM を使う。TVer / ABEMA / NHK ONE の DRM 保護ストリーム
  も Google Chrome で見る。chromium-browser には Widevine CDM がない
  ため DRM は再生できないが、H.264/MSE の非 DRM チャンネルは見られる)。
  Google Chrome の Linux 版は公式には x86_64 のみ (32bit 版は廃止済み、
  ARM64 の公式ビルドなし。ARM では Chromium はあるが実 Chrome はない)。
  ブラウザの探索順は `TVJP_CHROME` (旧 `TV_VIEWER_CHROME` も読む) → `/opt/google/chrome/chrome`
  → `chromium-browser` (PATH) → `/snap/bin/chromium`。
  Chromium の場合は chromedriver も snap のもの (`/usr/bin/chromedriver`)
  を使い、プロファイルは `~/snap/chromium/common/tvjp-chrome`
  (snap からは実 `~/.cache` に書けないため) に置く。旧プロファイル
  `~/snap/chromium/common/tv-viewer-chrome` があり新プロファイルが
  なければ、旧プロファイルを使う。
- CEF バックエンドを使う場合のみ CEF ランタイムが必要
  (`~/.local/share/cef` に置くか、`CEF_PATH` で指定する。
  `scripts/bundle_cef.sh` で実行ファイルの隣に束ねることもできる)。
  ただし CEF は既定のビルドではコンパイルされない
  (`--features cef` で有効化。`make install FEATURES=cef`)。
- Rust 1.100.1 (`~/.cargo/bin/cargo`)
- 受信には gr-isdbt-jp の C++ スタンドアロン `rx1seg` を使う (Python は不要)。
  `rx1seg` は次の順に探す:
  1. 環境変数 `ISDBT_RX1SEG` (存在するパスのみ有効)
  2. `PATH` 中の `rx1seg` (gr-isdbt-jp の .deb は `/usr/bin/rx1seg` に入れる)
  3. 実行ファイルからの相対パス: リポジトリの隣に置いた
     `<repo>/../gr-isdbt-jp/build/apps/rx1seg`、またはリポジトリ内の
     `<repo>/gr-isdbt-jp/build/apps/rx1seg` (実行ファイルは
     `<repo>/target/{release,debug}/tvjp` にあるものとする)
  4. カレントディレクトリからの相対パス: `gr-isdbt-jp/build/apps/rx1seg`、
     `../gr-isdbt-jp/build/apps/rx1seg`
  想定する配置は、gr-isdbt-jp の .deb をインストールする形。ビルドツリーから
  使う場合は、2つのリポジトリを並べて置く形:
  ```
  <parent>/
    tvjp/      (このリポジトリ)
    gr-isdbt-jp/    (ビルド済み。build/apps/rx1seg があること)
  ```
  どれも見つからない場合はワンセグを利用不可とし、tvjp 自体は起動して Web チャンネルを視聴できる。ワンセグチャンネルを選ぶと「rx1segが見つかりません」と表示し、クラッシュしない。旧 Python フローグラフ用の
  `ISDBT_GRISDBT_BUILD` は不要になった。
- Rust 1.100.1 (`~/.cargo/bin/cargo`)

## ビルド

```sh
cd ~/tvjp
cargo build --workspace --release
```

> `--workspace` が必須。ルートはパッケージ兼ワークスペースルートのため、素の `cargo build` では tvjp だけがビルドされ、`libtvjp_oneseg.so` (player クレート) がビルドされない。
>
> CEF / Servo は既定ではコンパイルされない (Cargo の `cef` / `servo`
> feature で opt-in)。有効化するには `cargo build --workspace --release
> --features cef,servo` とする。`make install FEATURES=cef` でもよい
> (FEATURES に cef を含む場合のみ CEF ランタイムもインストールされる)。

### ワンセグ再生部 (libtvjp_oneseg.so) — FFmpeg がなくても起動する

ワンセグの TS 分離・H.264/AAC 復号・リサンプル・スケール (FFmpeg) は、別クレート `player/` (tv-player 0.1.0) を cdylib (`libtvjp_oneseg.so`) としてビルドし、メインバイナリは FFmpeg を直接リンクしない。ワンセグ視聴開始時に `libloading` (dlopen) で読み込む。読み込みに失敗しても tvjp 自体は起動し、Web チャンネルは視聴できる。ワンセグは利用不可となり、その旨を地デジ欄とステータス行に表示する。

- 検索順: `TVJP_PLAYER_LIB` (旧 `TV_VIEWER_PLAYER_LIB` も読む。指定時はフォールバックなし) → 実行ファイルの隣 (`<exe-dir>/libtvjp_oneseg.so`) → `<exe-dir>/../lib/tvjp/libtvjp_oneseg.so` → `/usr/lib/tvjp/libtvjp_oneseg.so` → `/usr/local/lib/tvjp/libtvjp_oneseg.so` (各段で旧 `lib/tv-viewer/` の場所もフォールバックとして探す)。ABI バージョンを確認し、合わなければ読み込まない (FFmpeg のバージョン違いは読み込み失敗にとどまり、起動には影響しない)。
- `make install` はバイナリと一緒に `$(PREFIX)/lib/tvjp/libtvjp_oneseg.so` にインストールする (既定 `~/.local/lib/tvjp/`)。
- 2026-12-24 のリネーム (項目4): 旧名 `libtv_player.so` から `libtvjp_oneseg.so` に改名した。変わったのはファイル名だけで、クレート名 `tv-player`、C ABI シンボル (`tv_player_*`、ABI バージョン 1)、環境変数 `TVJP_PLAYER_LIB` は変更なし。`make install` は `$(LIBDIR)` に残る旧名ファイルを除去する。deb のアップグレードでは新バージョンに含まれない旧名ファイルは dpkg が除去する。
- VA-API (`--hwaccel vaapi`) も FFmpeg 経由のため、FFmpeg がない場合は VA-API も利用できない。
- ライセンス境界は維持する: FFmpeg は LGPL、tvjp の Rust コードは CC0、rx1seg は GPL の別プロセス。

CEF (`--features cef` を指定した場合のみ) は初回ビルド時に自動でダウンロードされる (`~/.local/share/cef` に置くと
次回以降のビルドが速くなる。`cef-rs` リポジトリの `export-cef-dir` で作れる)。
実行時に CEF ランタイムが必要なため、バイナリの隣に束ねる:

```sh
./scripts/bundle_cef.sh   # libcef.so や .pak、Widevine CDM (あれば) を target/release/ にコピー
```

## インストール

```sh
cd ~/tvjp
make install   # ~/.local/bin に入る (sudo 不要)
```

`make install` は次を入れる:

- バイナリ: `~/.local/bin/tvjp`
- CEF ランタイム (FEATURES に `cef` を含む場合のみ): `~/.local/bin/` の隣に libcef.so 等を束ねる (バイナリは `-rpath $ORIGIN` でリンクされているため、ランタイムはバイナリの隣に置く必要がある。`scripts/bundle_cef.sh` と同じ流儀。CEF ランタイムがない場合はインストールがエラーで止まる。`$CEF_PATH` または `~/.local/share/cef` に CEF ランタイムを置くこと。既定の `make install` ではインストールされない)
- Widevine CDM: `/opt/google/chrome/WidevineCdm` へのシンボリックリンクを置く (複製しない。DRM サービスに必要。Chrome 側に CDM が無い場合は `target/release/WidevineCdm` へのリンクにフォールバックする。なければ DRM は再生できない)
- ランチャー: `~/.local/share/applications/tvjp.desktop`
- アイコン: `~/.local/share/icons/hicolor/scalable/apps/tvjp.svg`
- 設定: `~/.local/bin/channels.toml` (初回のみ入れる。2回目以降は [[web]] を含むものは上書きしないため、画面で保存した音声モード等の設定が消えない。インストール済みのものが isdbt-viewer のもの ([[web]] なし) だった場合は channels.toml.bak に退避して tvjp のものに置き換える。インストール先の channels.toml は isdbt-viewer と共有される)

インストール後はアプリメニューから「TVJP - Television Viewer for Japanese Programs」(テレビビューア) を選んで起動できる。`~/.local/bin` が PATH に入っていない場合は、再ログインするか `~/.profile` を確認すること。

Web チャンネル用の chromedriver は `make install` でも deb でも入らない（2026-12-19 の方針変更：ブラウザのバージョンは環境で変わるため同梱しない）。インストール済みの Chrome に合うものを初回利用時に自動ダウンロードする（詳細は「Webチャンネル」の節を参照）。手動で用意する場合は `~/.local/bin/chromedriver` などに置くこと。

ダウンロードした chromedriver zip の検証（3-2、opt-in）: 既定では検証は
`--version` によるメジャー確認のみ。`TVJP_VERIFY_CHROMEDRIVER=1` を指定すると、
ダウンロードした zip のサイズと MD5 を Google Cloud Storage のオブジェクト
メタデータ（`storage/v1/b/chrome-for-testing-public/o/...`、認証不要）と照合し、
zip の SHA-256 もログに記録する。不一致ならダウンロードを削除してエラーにする。
メタデータが取得できない場合は warn を出して未検証のまま続行する（既存動作への
フォールバック）。キャッシュ済みの正常なドライバがある場合は再ダウンロード・
再検証しない。なお当初の想定（`known-good-versions.json` に各バイナリの sha256
がある）は誤りだった。2026-12-26 に実測したところ、CFT の JSON エンドポイント
（`known-good-versions.json` / `known-good-versions-with-downloads.json` /
`last-known-good-versions-with-downloads.json` /
`latest-patch-versions-per-build-with-downloads.json`）はいずれもダウンロードごとに
`platform` と `url` しか含まず sha256 は 0 件で、ダッシュボードの HTML にもなく、
`.sha256` サイドカーも存在しない。Google がその zip について公開している唯一の
ハッシュが GCS オブジェクトメタデータの MD5（と CRC32C・サイズ）であるため、
それによる照合を実装した。`TVJP_CHROMEDRIVER` 等で指定された任意パスの
ドライバや、ブラウザバージョン不明時の無検査フォールバックは従来通り warn の
ままで、厳格化しない。

システム全体に入れる場合 (sudo が必要):

```sh
sudo make install PREFIX=/usr/local
```

アンインストール:

```sh
make uninstall   # PREFIX/DESTDIR を指定した場合は同じものを付けること
```

アンインストールしても `channels.toml`（GUIで保存した音声モード等の設定）は残ります。不要な場合は手動で削除してください。

パッケージング用にステージングする場合: `make install DESTDIR=/tmp/stage`

## deb パッケージ

`scripts/build-deb.sh` でバイナリ deb を組み立てる
(`tvjp_0.7.3-1_amd64.deb` と `tvjp-debug_0.7.3-1_amd64.deb` を `deb/` に作る。
deb ファイルは git 管理外)。PPA 向けのソースパッケージではなく、
シンプルなバイナリ deb である。Rust の依存関係 (thirtyfour、eframe、
tokio など) はビルド時に cargo が解決してバイナリに組み込むため、
deb 化では個別のパッケージ化は不要。PPA をやることになったらそのときに
ソースパッケージ化する (control ファイルの内容やファイル配置は流用できる)。

リリースの手順（バージョンバンプ、タグ打ち、GitHub Actions でのビルドと公開、失敗時の復旧）は [RELEASE.md](RELEASE.md) を参照。

- バージョン: Cargo.toml のバージョン (0.7.3) に Debian リビジョン -1
  を付けたもの (0.7.3-1)。スクリプトが Cargo.toml から読む。
  0.2.0 系列では -1 から -4 まで上がった (-2 は chromedriver の同梱、
  -3 は chromedriver のバージョン照合とダウンロードフォールバック、
  -4 は chromedriver がない場合のエラーメッセージ改善)。
  新しい上流バージョン 0.7.0 ではリビジョンを -1 に戻した。
- ビルド: ビルドマシン上で `cargo build --workspace --release`。
  非対話 SSH では cargo が PATH にないため、スクリプトの先頭で
  `export PATH="$HOME/.cargo/bin:$PATH"` する。バイナリは
  `RUSTFLAGS="--remap-path-prefix=$HOME=/build"` と
  `CFLAGS`/`CXXFLAGS` の `-ffile-prefix-map`/`-fdebug-prefix-map`/
  `-fmacro-prefix-map` でビルドし、埋め込まれるパスから個人パス
  (`$HOME/...`) を除く。依存クレートのパニック位置文字列が
  cargo registry の絶対パスを含むため、通常ビルドではバイナリに
  1000 件超の `$HOME` 配下のパス文字列が入る。RUSTFLAGS だけでは
  aws-lc-sys が C ソースパス (`__FILE__`) を .rodata に埋め込むため
  103 件残る (strip しても消えない)。スクリプトはビルド後に
  `strings` で件数を確認し、残っていれば失敗させる (件数判定に
  すること。`set -o pipefail` 下で `grep -q` を使うと、最初の一致で
  終了した grep のせいで strings が SIGPIPE で死に、パイプラインが
  非ゼロとなって誤って通過してしまう)。
- `tvjp` の内容:
  - `/usr/bin/tvjp` (バイナリ)、`/usr/bin/tv-viewer` (tvjp へのシンボリックリンク)
  - `/usr/lib/tvjp/libtvjp_oneseg.so`
  - `/usr/share/applications/tvjp.desktop`、`/usr/share/icons/hicolor/scalable/apps/tvjp.svg`
  - `/usr/share/tvjp/channels.toml` (既定の channels.toml。conffile にはしない)
  - `/usr/share/doc/tvjp/` に README.md、CHANGELOG.md、CC0-1.0.txt、copyright
  - control: Depends は `google-chrome-stable | chromium-browser`。
    libav* (libavformat62、libavcodec62、libavdevice62、libswscale9、
    libswresample6、libavutil60) と gr-isdbt-jp は Suggests
    (Recommends ではない)。postinst は update-desktop-database と
    gtk-update-icon-cache (利用可能な場合)。ldconfig は不要
    (libtvjp_oneseg.so は dlopen で読み込むため、リンクはしない)。
- `tvjp-debug` の内容 (Architecture: amd64。コンパイル済みのプローブバイナリを含むため all ではない):
  - `/usr/bin/tvjp-gui-debug` (scripts/gui-debug.sh のコピー)
  - `/usr/bin/tvjp-host-present-probe` (tools/host-present-probe のバイナリ。ホスト Wayland コンポジタの commit→present 遅延を wp_presentation で測る。`--frames 1200` 既定で約 20 秒。実測では GNOME Mutter で平均約 50ms)
  - `/usr/share/doc/tvjp-debug/README` (簡単な使い方)
  - control: Depends は `tvjp, xvfb, maim, xdotool, x11-utils`。
- CEF は既定で無効のため、CEF ランタイムも WidevineCdm も含めない。
  FEATURES に cef を含むビルドはスクリプトが拒否する。
- 組み立ては `dpkg-deb --root-owner-group -b` (root 以外でビルドしても
  ファイルの所有者が root:root になるようにする)。
- 検証: `dpkg-deb --info` / `--contents` で control とファイル配置を確認し、
  `dpkg-deb -x` で展開して `tvjp --diagnostics` のスモークテストを行う。
  lintian は検証環境に未インストールのため実行していない。
  `sudo dpkg -i` での実インストールテストはできない (パスワードなし
  sudo がないため)。実インストールテストは実機での確認が必要。
- channels.toml のシステム既定パス: 探索順は `--channels` 引数 →
  `./channels.toml` → `~/tvjp/channels.toml` (旧名も) →
  `/usr/share/tvjp/channels.toml` → 実行ファイルの隣。
  システム既定から読み込んだ場合は、GUI 起動時に初回だけ
  `~/tvjp/channels.toml` へコピーし、以後はユーザー側のコピーを使う
  (`src/config.rs` の `writable_config`。コピーに失敗した場合は
  警告ログを出して読み取り専用で継続し、クラッシュしない)。
  ヘッドレスモード (`--diagnostics` など) ではコピーしない。
- 別ユーザーでの実行 (2026-12-19 の問題1): deb を入れただけでは、別ユーザーで
  チャンネル更新ができなかった。原因は chromedriver が `~/.local/bin` の
  ユーザー個人のものだけで、別ユーザーにはドライバが見つからず
  selenium-chrome バックエンドが無効 (`--diagnostics` で `chromedriver: null`、
  `selenium_chrome: false`) だったため。システム全体の chromedriver は
  `/usr/bin/chromedriver` しかなく、これは Chromium snap のスタブで
  Google Chrome 用には使えない。修正: deb と `make install` が
  Chrome for Testing の chromedriver を同梱し (`/usr/lib/tvjp/chromedriver` /
  `<prefix>/lib/tvjp/chromedriver`)、探索順に加えた。channels.toml 自体は
  システム既定 (`/usr/share/tvjp/channels.toml`) から読め、初回コピーも
  動くことを新規ユーザー相当 (HOME を空の一時ディレクトリ) のテストで確認。
  なお channels.toml がどこにもない場合 (deb 未インストールなど)、
  従来は GUI が stderr のエラーだけで無言終了していたが、2026-12-19 からは
  理由と対処法を示す小さなウィンドウを出してから終了する
  (`src/main.rs` の `missing_config_error`)。

- 別ユーザーでの実行の再調査 (2026-12-19 の問題3): 前回の修正 (deb への
  chromedriver 同梱、channels.toml 未検出時のエラー表示) の後も、別ユーザーで
  チャンネルが表示されずチャンネル更新もできないと報告された。再調査の結果、
  インストールされている deb は 0.2.0-1 のままで、0.2.0-3 は `deb/` にあるが
  未インストールだった (`dpkg -l tvjp` で確認)。0.2.0-1 は chromedriver を
  同梱していないため `/usr/lib/tvjp/chromedriver` が存在せず、別ユーザーでは
  `--diagnostics` が `chromedriver: null` / `selenium_chrome: false` となり
  チャンネル更新ができない。これが更新失敗の原因である。一方
  `/usr/share/tvjp/channels.toml` は 0.2.0-1 由来で存在し、インストール済み
  バイナリの `--diagnostics` でも新規ユーザー相当 (HOME を空の一時ディレクトリ)
  でもシステム既定から 143ch が読めることを確認したため、「チャンネルが全く
  表示されない」点は deb 未インストールだけでは説明できない。別ユーザーが
  実行したバイナリが `/usr/bin/tvjp` (0.2.0-1) か `~/.local/bin/tvjp`
  (他ユーザーからは読めない。`~/.local` は 700) かは未確認であり、deb
  0.2.0-4 のインストール後の実ユーザーでの再確認が必要。deb 0.2.0-3 の
  中身は `dpkg-deb --contents` で確認済み (chromedriver は root:root
  755、channels.toml は root:root 644 で全ユーザーから読める) で、
  `dpkg-deb -x` で展開したツリーから新規ユーザー相当で `--diagnostics`
  を実行し、chromedriver が解決され `selenium_chrome: true` になることと、
  展開した channels.toml が読める (141ch) ことを確認した。
  仮説「deb をインストールすれば別ユーザーでも表示・更新できる」は
  `--diagnostics` の範囲で検証済みで、GUI での実ユーザー確認が残っている。
  コード側の修正: chromedriver がない場合のエラーを日本語で対処法付きに
  した (`src/chrome.rs` の `start_inner` と `run_driver` のエラー、
  `src/refresh.rs` の context)。チャンネル更新に失敗するとステータス行に
  「チャンネル更新に失敗: チャンネル更新用の Chrome を起動できません: ...」
  と出る。さらに、ドライバが壊れていて全セクションが失敗した場合
  (最後の手段の候補で起動を試みて失敗する形) は、従来は「ABEMA 失敗 / ...」
  だけだったが、要約の末尾に「chromedriver が起動しませんでした。
  deb パッケージでインストールした場合は deb を入れ直してください」と
  対処法を付ける (`src/refresh.rs` の `driver_failed`。全セクション失敗
  かついずれかの失敗理由に chromedriver が含まれる場合のみ)。
  channels.toml がどこにもない場合のエラーウィンドウは前回から
  あり、deb の入れ直しを案内する文言になっている。
  なお、調査中に実機の deb が 0.2.0-3 にインストールされた (実機での作業)。
  インストール後の確認: 新規ユーザー相当で `/usr/bin/tvjp --diagnostics`
  を実行し、chromedriver が `/usr/lib/tvjp/chromedriver` から解決され
  `selenium_chrome: true` になることと、channels.toml がシステム既定から
  読める (9ch / 141ch) ことを確認した。

## 起動方法

```sh
# ライブ視聴 (ch27 NHK G で自動起動)
./target/release/tvjp

# 録画TSファイルの再生
./target/release/tvjp --file <録画TSファイル>

# ヘッドレス復号テスト (GUIなしで復号し、1枚PNGを保存)
./target/release/tvjp --play-file <ts> --png-out /tmp/frame.png

# ヘッドレス受信テスト (GUIなしで約20秒受信し、パケット数・sync率を表示)
./target/release/tvjp --live-test ch27 20

# ヘッドレス受信+復号テスト (最初のフレームが出てから20秒ぶん復号し、PNGを保存)
./target/release/tvjp --live-decode ch27 20
```

デスクトップで使う場合: `make install` 後はアプリメニューから「TVJP - Television Viewer for Japanese Programs」を選んで起動できる。ターミナルから上記のコマンドで起動することもできる。
初回起動・チャンネル切替から映像が出るまで 10〜25 秒ほどかかる
(rx1seg 起動 + TMCC ロック + ストリーム判定のため)。
音声は ALSA の既定出力 (48kHz ステレオ) から出る。

## VA-API ハードウェア復号 (オプション、既定はソフトウェア復号)

Haswell iGPU の VA-API で H.264 復号できる (ドライバ Intel i965 2.4.1、
`VAProfileH264ConstrainedBaseline/Main/High` の VLD に対応)。
有効化は2通り (CLI が優先):

```sh
./target/release/tvjp --hwaccel vaapi            # GUI / --play-file / --live-decode すべてで有効
# または channels.toml に hwaccel = "vaapi" と書く (永続化)
```

要件: `/dev/dri/renderD128` が読めること (render ノードへのアクセス権が必要)。
デバイスは環境変数 `ISDBT_VAAPI_DEVICE` で変更できる。
dpkg 上 `i965-va-driver` は not-installed と表示される環境でも、
`/usr/lib/x86_64-linux-gnu/dri/i965_drv_video.so` が存在すれば動く。

フォールバック: VA-API の初期化・オープンに失敗したら警告を出して
ソフトウェア復号に切り替わる (クラッシュ・終了しない)。
画面の状態行には実際に使われているデコーダが「VA-API」/「ソフトウェア」
と表示される (フレームから判定したもの)。

注意: ワンセグ (320x180) では CPU 使用率の差はほとんどない。フルセグ
(1920x1080) や弱い CPU で効いてくる想定。Xvfb 上の GUI でも VA-API は
使える (render ノードを直接使うため)。

## チャンネル

`channels.toml` に 9ch (ch18 tvk / ch20 TOKYO MX / ch21 フジ / ch22 TBS /
ch23 テレ東 / ch24 テレ朝 / ch25 日テレ / ch26 NHK E / ch27 NHK G)。
ドングルの周波数誤差 -75ppm の補正 (`指定周波数 = 中心周波数 × (1 - 75e-6)`) と
GI 1/8 を受信側で適用する。

## ジャンル

画面上部の「ジャンル:」ラジオボタンで選んだジャンルだけがチャンネル
リストに表示される。既定は「総合」。
ドロップダウンは開くと別ウィンドウの Chrome に隠れてしまうため、
常時表示のラジオボタンにした (2026-12-17)。
ジャンルは `channels.toml` の各エントリの `genre` フィールドで決まり、
ジャンルがないエントリ (ワンセグ全チャンネルなど) は「総合」になる。

ジャンルの一覧は Rチャンネル TV (https://channel.rakuten.co.jp/tv) の
ジャンルタブをベースにしている (2026-12-17 確認: ニュース／報道,
スポーツ, 情報／ワイドショー, ドラマ, 音楽, バラエティ, 映画,
アニメ／特撮, ドキュメンタリー／教養, 趣味／教育, キッズ,
その他（年齢制限）; 「全57チャンネル」)。短い名前でサービスをまたいで
共有する (例: ニュースは Rチャンネル ニュース／報道と YouTube Live
News、アニメは Rチャンネル アニメ／特撮と ABEMA アニメ)。
ABEMA の CM チャンネル (CM 専用のチャンネル) は「情報」に入り、
「年齢制限」には Rチャンネル TV の年齢制限チャンネル (5ch) が入る
(一覧に表示するのみで、年齢制限の内容自体は tvjp では再生しない)。
VTuber はニコニコ生放送のカテゴリ用に追加した。
ジャンルの再編 (2026-12-17): 映画はドラマに、バラエティは情報に、
キッズはアニメに、ゲームは趣味に統合し、情報／ワイドショーは情報に、
ドキュメンタリー／教養は教養に、趣味／教育は趣味に改名した。
「その他」ジャンルはなくした。現在のジャンルは 11 個:
総合、ニュース、スポーツ、情報、ドラマ、音楽、アニメ、教養、趣味、
VTuber、年齢制限。

割り当て (`channels.toml`):
- 趣味: Twitch、ニコニコ生放送「ゲーム」
  (https://live.nicovideo.jp/recent?tab=live)、「ニコ生ゲーム」
  (https://site.live.nicovideo.jp/recent/namagame.html)、
  YouTube Live ゲーム (https://www.youtube.com/gaming)。
  ABEMA の「麻雀」「将棋」「釣り」を含むチャンネルも趣味。
  Rチャンネル TV の「趣味／教育」も趣味になる。
- VTuber: ニコニコ生放送「VTuber」
  (https://live.nicovideo.jp/recent?tab=vtuber)。
- ニュース: ABEMA の「NEWS」または「ニュース」を含むチャンネル
  (ABEMA NEWS、ABEMA NEWS会見。名前はそのまま。「NEWS」を除くと
  「ABEMA NEWS」が「ABEMA」になり、既存の「ABEMA」(abema-anime、
  アニメ) と重なるため)、YouTube Live ニュース (チャンネルごとに展
  開。ライブタブの「ライブ配信中 - ニュース」シェルフから「チャンネ
  ル更新」で取得。2026-12-18 は 12ch)、TBS FREE (ライブは 24時間ニュース)。
- スポーツ: YouTube Live スポーツ (https://www.youtube.com/sports)、
  ABEMA の「SPORTS」「格闘」「プロレス」「競輪」「オートレース」
  「BOATRACE」「ボートレース」を含むチャンネル。「釣り」は趣味に移した。
- ドラマ: ABEMA の「ドラマ」「時代劇」「コメディ」「ロマンス」を
  含むチャンネル。名前から「ドラマ」を除く (「時代劇」は残す)。
  Rチャンネル TV の「映画」もドラマになる。
- アニメ: ABEMA の「アニメ」「異世界」「ファンタジー」「ジャンプ」
  を含むチャンネル。名前から「アニメ」を除く。「ジャンプ」は広すぎる
  可能性があるため、ソースに注釈あり。名前から決まらないチャンネルは
  Wikipedia でアニメ判定する (後述)。
  Rチャンネル TV の「アニメ／特撮」「キッズ」もアニメになる。
- 音楽: ABEMA の「HIPHOP」を含むチャンネル。
- 情報: ABEMA の CM チャンネル (「CM」を含むチャンネル名。CM 専用の
  チャンネルが対象で、コマーシャル一般のことではない。特定のジャンルが
  決まる名前はそちらが優先される)。
  Rチャンネル TV の「情報／ワイドショー」「バラエティ」も情報になる。
- 教養: Rチャンネル TV の「ドキュメンタリー／教養」が教養になる。
- 年齢制限: Rチャンネル TV の年齢制限チャンネル (5ch。バックエンド
  API から取得する。後述)。一覧に表示するのみで、年齢制限の内容自体は
  tvjp では再生しない。将来の CS 対応でもこのジャンルを使う。
- TVer の地上波系列 (日テレ系、テレ朝系、TBS系、テレ東系、フジ系)
  はジャンルキーワードがないため「総合」になる。

ジャンル内での並び順は、国内 → 海外 → アジア → 韓国 → 中国 → 英語
(キーワードは実際のチャンネル名から決めた。「海外ドラマ映画」
が海外、「アジアドラマ」がアジア、「韓国…」が韓国、「中国…」が中国、
「[英語]…」が英語で最後、それ以外は国内。「K」を
接頭辞に持つ名前 (「K WORLD」など) も韓国にする)。

### チャンネル更新ボタン

画面上部の「チャンネル更新」ボタンを押すと、サイトを Selenium
(使い捨ての Chrome プロファイル) で開いてチャンネル名と ID を
取得し、`channels.toml` の自動更新セクションを書き換えて再読み込み
する。ABEMA は API (https://api.abema.io/v1/channels) から取得し、
ジャンル判定と名前短縮も適用する。ジャンルが名前から決まらない
チャンネルは、日本語版 Wikipedia (MediaWiki API) でアニメ判定する
(「Infobox animanga」または「TVAnime」があればアニメ。「[名前]」と
「[名前] (アニメ)」の両方を検査)。ABEMA API にはジャンル情報はない。
Rチャンネル TV のチャンネルは、TV ページが読み込むバックエンド API
(https://backendapi.channel.rakuten.co.jp/platform/content/channels?platform=WEB)
から取得する (全年齢 53ch + 年齢制限 5ch)。ジャンルは API の genreId
から決める (1 ニュース、2 スポーツ、3 情報、4 ドラマ、
5 音楽、6 情報、7 ドラマ、8 アニメ、9 教養、
11 趣味、13 アニメ、14 年齢制限)。TV ページの
`div.chakra-skeleton > img` の alt は番組タイトルしか取れないため
(後述)、件数だけ報告する。TVer は各系列の
安定した URL (日テレ系 /live/ntv、テレ朝系 /live/ex、TBS系 /live/tbs、
テレ東系 /live/tx、フジ系 /live/cx) で切り替える。TBS FREE / NHK は
チャンネル名を抽出して結果に表示するだけ (URL は変わらないため
書き換えない)。TBS FREE の抽出は `.sliderRefocus` の aria-label を
使う (ライブは 24時間ニュースのみ)。TVer のチャンネル数は決め打ち
しない (独立局が増える可能性があるため)。

Rチャンネル TV の注意: `div.chakra-skeleton > img` の alt 属性は
チャンネル名ではなく現在放送中の番組タイトルである
(2026-12-17 確認: alt の一覧が番組表の番組タイトルと一致)。
そのため Rチャンネル TV のチャンネルごとのエントリは alt からは
作れない。ジャンル選択の `<select name="ジャンル">` が自動操作では
再フィルタされない (JS での value 代入、WebDriver クリック、
ポップアップ除去のいずれも 52ch の既定表示のまま) ため、TV ページが
読み込むバックエンド API から名前・ID・ジャンルを取得してエントリを
作る (全年齢 53ch + 年齢制限 5ch、genreId 14 は R15+;
`?channel=<id>` が各チャンネルの URL)。年齢制限チャンネルは一覧に
表示するのみで、年齢制限の内容自体は tvjp では再生しない。
チャンネル名は API のものをそのまま使う (「日テレNEWSセレクト
グルメや生活情報、ニュース解説満載！」のようにタグラインを含む
名前もある)。`?channel=<id>` の初期ロード時ディープリンクは未確認
だが、エントリの正規リンクとして採用している。

## 再生の停止と再開

ステータスバー左端の ■ / ▶ ボタンで現在の再生を止めたり再開したりする
(2026-12-24、以前は「総合」ジャンルのチャンネル一覧にあった「停止」
ボタンをステータスバーへ移動)。再生中は ■、停止中は ▶ が表示され、
停止中は隣に「○ 停止中」と出る。まだ何も再生していないときは ▶ は
押せない。ワンセグ・Web チャンネルのどちらにも効く。ボタンの
ツールチップ (ホバー表示) には「停止」/「再生」が出る。

ステータスバー左端にはチャンネル操作のボタン群がある (2026-12-24、
バッチ3): |◀◀ (前のチャンネル)・■/▶ トグル・▶▶| (次のチャンネル)
の並びで、その右に少し空白を空けて ⛶ (全画面) ボタンがある。
|◀◀ / ▶▶| は `play_prev_channel` / `play_next_channel` を呼ぶ
(MPRIS の Next / Previous と同じメソッドで、ジャンル内を巡回する)。
⛶ は `toggle_fullscreen` を呼び、F11 キーと同じ全画面化・復帰を
する。上部パネルの「全画面 (F11)」ボタンは ⛶ への一本化のため
除去した。全画面中はステータスバー自体が隠れるため、終了は F11
キーと「全画面表示中 — F11で終了」の表示で行う。

内部処理は `ViewerApp` のメソッド (`src/app.rs`): `stop_playback` /
`resume_playback` / `is_playing`。停止したチャンネルは `last_played`
に覚えておき、再開はそこから再開する (メディアキー項目もこの
メソッドを使う)。

- ワンセグ / ファイル: 受信・再生を止める (ライブ放送は一時停止
  できないため、再開はチャンネルの再受信)。停止しても選択中の
  チャンネル表示と最後のフレームは残る。
- Web (selenium-chrome): ページのメイン `<video>` を `v.pause()` で
  止める (Chrome は開いたまま。`ChromeBackend::pause_video` /
  `resume_video` は FFI のヘッドレス再生制御と同じメイン video
  選択規則の JS を使う)。再開は `v.play()` (Promise が解決するのを
  待つ)。プレイヤーが素の `play()` を拒否する場合はチャンネルを
  開き直す (TVer が `play()` を abort する場合など)。
- Web (CEF): ページを about:blank にする (一時停止の API がない)。
  Servo: ウィンドウを閉じる。いずれも再開はチャンネルを開き直す。

チャンネル切替や終了時の全停止は従来通り `stop_playback_inner(true)`
(受信・再生の停止に加え、現在のチャンネル表示を消し、Chrome / Servo
を閉じる)。`stop_playback` はユーザー操作の停止専用で、切替経路からは
呼ばない。

## Chrome 異常終了時の再起動 (3-3、2026-12-26)

Chrome (chromedriver / Chrome プロセス / ドライバスレッド) が異常終了
しても、従来はステータス行にエラーを出すだけで復旧手段がなかった
(チャンネルを離れて戻るか、アプリ再起動しかない)。自動再起動はしない
(Kimura の決定4、2026-12-25)。代わりに、死亡を検出したら再生ボタン
(■/▶ トグル) が Chrome 再起動ボタンに切り替わり、ユーザーが押すと
現在の Web チャンネルを開き直す。

- 検出 (ドライバスレッド側、`src/chrome.rs` の `run_driver`):
  約 500 ms 間隔 (`CHROME_HEALTH_CHECK_INTERVAL`) で chromedriver への
  TCP 接続と、セッションがある間の Chrome プロセスの生存 (chromedriver
  の子孫プロセスがいるか) を確認する。誤検出による不要な再起動を避ける
  ため、**連続 3 回の失敗 (`CHROME_HEALTH_CHECK_MAX_FAILURES = 3`、約
  1.5 秒) で死亡確定**とし、1 回の失敗では何もしない。死亡確定時は
  セッションを破棄し (quit を待たない。ドライバが死んでいるため quit は
  失敗するかハングする。終了はその後のプロセスグループ kill が行う)、
  `running = false` + `last_error` を設定してドライバスレッドを終える。
  ナビゲーション実行中 (最大 45 秒) はループが塞がるため、チェックは
  その分だけ遅れる。
- 検出 (GUI 側、`src/app.rs` の `poll_chrome_death`、毎フレーム):
  `state().running == false && last_error.is_some()`、ドライバスレッド
  の死亡 (`ChromeBackend::thread_alive()`)、または embedded Wayland
  サーバーからの Chrome の切断 (`EmbeddedServer::client_gone()`:
  一度でもクライアントが接続した後に 0 人になった場合) のいずれかで
  死亡とみなす。検出したらバックエンドを破棄し (`close_chrome` 相当)、
  `chrome_dead` を立てる。ステータス行には「Chrome が終了しました。
  ↻ボタンで再起動できます(理由)」と出す。
- 再起動ボタン: ステータスバーの ■/▶ トグルが「↻」に変わる (ホバー
  表示「Chrome再起動 — Chrome を起動し直してチャンネルを開き直しま
  す」)。押すと `restart_chrome` が現在の Web チャンネルで
  `start_chrome_channel` を呼び直す (新しいバックエンドを起動し、保留
  していたナビゲーションから再生し直す)。チャンネルを離れるか、新しい
  バックエンドが起動するとボタンは通常の ■/▶ に戻る。
- Wayland 切断も同一の再起動パスに載せる (上記の `client_gone` 検出)。
  Chrome プロセス自体は chromedriver が管理するため、セッションの作り
  直しで復旧できる。embedded サーバー自体の再起動は不要 (サーバーは
  tvjp 側で生き続け、新しい Chrome が同じソケットに接続する)。
- `ChromeBackend::close()` の join に 15 秒のタイムアウト
  (`CHROME_CLOSE_JOIN_TIMEOUT`) を付けた。超過時は warn ログを出して
  join を切り離したスレッドに任せ、GUI を無期限に止めない。
- 一時停止/再開の同期 eval は非同期化せず、タイムアウトを短くした
  (`pause_video` 10 秒→3 秒、`resume_video` 15 秒→3 秒)。どちらも
  GUI スレッドでブロックする eval だが、停止/再開はベストエフォートの
  トグルで、失敗時のフォールバック (再開失敗時はチャンネルを開き直す、
  停止失敗時は警告のみ) が既にあるため。非同期化はボタンのための複数
  フレームにまたがる状態機械が必要になり、見合わない。`video_state`
  は従来通り `video_state_async` を使う (読み込みポーリング)。
- テスト: `chrome_lifecycle_chromedriver_kill_restart` (ignore 付き、
  `src/chrome.rs` の tests)。chromedriver を kill してヘルスチェック
  が死亡を検出すること、バックエンドを閉じて再起動できることを確認する
  (ヘッドレス)。実 GUI での ↻ ボタン切り替え・押下の確認は未検証。

## 読み込み中表示

チャンネル選択から再生が確認されるまで、■/▶ トグルボタンは読み込み
中表示 (⏳) になる (2026-12-24、バッチ3)。読み込み中の定義は
バックエンドごとに次の通り (開始〜再生確認まで)。

- ワンセグ / ファイル: `start_player` から最初のフレームが表示される
  まで (テクスチャができるまで)。受信・復号が始まって映像が出た時点で
  読み込み中は終わる。受信できないチャンネルでは映像が出ないため
  読み込み表示のままになる。
- Web (selenium-chrome): `start_chrome_channel` からメイン `<video>`
  の状態が `loading: false` になるまで。`poll_web_loading` が 1 秒間隔
  で `VIDEO_STATE_JS` を非同期 eval (`ChromeBackend::video_state_async`、
  `set_video_volume_async` と同じ手口) し、最大 60 回 (60 秒) まで待つ。
  60 秒経っても確認できない場合は読み込み表示をやめ、■/▶ に戻る
  (ログインページなど video が出ないページで読み込み表示が残り続ける
  のを避けるため)。
- Web (CEF): 最初のタイルフレームが届くまで (video 状態のポーリング
  経路がないため)。Servo: バックエンドが running になるまで。
- 停止・エラー・EOF で読み込み中は解除される。再開 (▶) で再び読み込み
  中になる (ワンセグは再受信、Web は再オープンまたは `v.play()`)。
  ただし Web で Chrome が開いたまま `v.play()` だけで再開できた場合
  は、video はすでに再生中のため読み込み中にはならない。
- デバッグ状態ファイル (`TVJP_DEBUG_STATE`) に `loading` を追加した。

FFI / Python API の `loading` フィールド (`tvjp_play_video` /
`Session.video()` が返す video 状態、`VIDEO_STATE_JS` /
`VIDEO_RESUME_JS` / `VIDEO_VOLUME_JS` の 3 つの形状で同じ定義):
video 要素がまだ無い (`exists: false`) とき、または video が一時停止
中で `currentTime == 0` かつ `readyState < 3` (再生に足るデータが
まだ無い) とき true。再生中、再生済み (`currentTime > 0`)、一時停止
でも準備完了 (`readyState >= 3`、たとえば自動再生がブロックされて
ユーザー操作待ち) のとき false。`pause()` / `mute()` / `volume()` /
`resume()` の返り値の video 状態にも同じフィールドが付く。

## メディアキー (MPRIS)

Wayland (GNOME) 環境では X11 のグローバルキーフックが使えないため、
メディアキーは MPRIS (D-Bus の `org.mpris.MediaPlayer2`) で受ける。
tvjp は `org.mpris.MediaPlayer2.tvjp` という名前で
`/org/mpris/MediaPlayer2` に `org.mpris.MediaPlayer2` /
`org.mpris.MediaPlayer2.Player` を出す。キーボードのメディアキーや
GNOME のメディアコントロール、`playerctl` / `dbus-send` から操作できる。
ワンセグ・Web チャンネルのどちらにも効く。

| メディアキー | MPRIS メソッド | 呼び出す `ViewerApp` メソッド |
|---|---|---|
| ⏹ (Stop) | `Stop` / `Pause` | `stop_playback` |
| ▶️ (Play) | `Play` | `resume_playback` |
| ▶️/⏹ トグル | `PlayPause` | `is_playing` により `stop_playback` / `resume_playback` |
| ⏭ (Next) | `Next` | `play_next_channel` |
| ⏮ (Previous) | `Previous` | `play_prev_channel` |

ドキュメントでの記号の対応表 (2026-12-24、バッチ3項目2): ドキュメントでは
停止・再生・次・前の操作を下の絵文字で書く。GUI のボタン表示そのものは
■ / ▶ のままで、画面表示を指す記述では旧記号をそのまま使う。

| 操作 | ドキュメントの絵文字 | 旧記号 (GUI の表示・メディアキーの刻印) |
|---|---|---|
| 停止 | ⏹ | ■ |
| 再生 | ▶️ | ▶ |
| 次のチャンネル | ⏭ | ▶▶\| |
| 前のチャンネル | ⏮ | \|◀◀ |

実装は `src/mpris.rs` (zbus 5、`tokio` feature)。停止・再生・チャンネル
切替のロジックは複製せず、上のメソッドを呼ぶだけである。D-Bus の処理は
専用スレッド (独自の tokio current-thread ランタイム) で行い、eframe の
メインスレッドをブロックしない。コマンドは `std::sync::mpsc` で GUI へ
渡し、`ViewerApp::logic()` の先頭で取り出して
`handle_mpris_command()` が振り分ける。コマンド到着時は D-Bus スレッド
から `egui::Context::request_repaint()` を呼ぶため、GUI がアイドル状態
(再描画の予定なし) でも次のフレームで処理される。`Quit` はビューポート
を閉じる (通常の終了と同じで、`Drop` が走り、tvjp が開いた Chrome が
終了する)。`Raise` は no-op (`CanRaise` は false)。

`PlaybackStatus` / `Metadata` はアプリの現在の状態を反映する。GUI が
毎フレーム `MprisState` (再生中か・表示タイトル・トラック ID) を共有
状態へ書き込み、D-Bus スレッドが 200ms ごとに変化を見て
`PropertiesChanged` を出す。`PlaybackStatus` は再生中 `Playing`、
停止中 (再開できるチャンネルを覚えている) `Paused`、何も再生したことが
ないとき `Stopped`。`Metadata` は `mpris:trackid`
(`/org/mpris/MediaPlayer2/tvjp/<1seg|web|file>/<id>`、D-Bus のオブジェクト
パスに使えない文字は `_` に置換) と `xesam:title` (`"ch27 NHK G"` のような
`id 名前`)。ライブ放送のため `mpris:length` は出さず、`Position` は 0、
`CanSeek` は false、`Seek` / `SetPosition` / `OpenUri` は受けて無視する。
`Volume` は常に 1.0 を返し、設定は無視する (音量 UI 自体は項目5で実装済みだが、MPRIS の `Volume` とはまだ結び付いていない。残課題)。

セッションバスが無い環境 (ヘッドレス実行など) では警告ログを出して
メディアキー無しで起動する (GUI の他の機能はそのまま動く)。

## 音声モード

二重音声 (主音声/副音声) の番組では、1つのステレオ AAC ストリームの
2チャンネルが主音声 (ch 0) / 副音声 (ch 1) になっている (デュアルモノ)。
そのまま再生すると両方の音が同時に聞こえるため、画面上部の
「音声: 主音声 / 副音声 / ステレオ」で切り替える。主音声は ch 0 を両耳へ、
副音声は ch 1 を両耳へ、ステレオはそのまま再生する。切り替えは再起動なしで
次の音声チャンクから反映される。選択は `channels.toml` の `audio_mode`
("stereo" 既定 / "main" / "sub") に保存され、次回起動時にも使われる。

## 音量

画面下部のステータスバー (`Panel::bottom("status")`) 右端に音量調節がある
(2026-12-24、バッチ3): スピーカーボタンとスライダーで、再生中のソース
の音量を変える。スピーカーボタンの表示はミュート状態で変わり
(🔊 / 🔇)、クリックでミュートのオン/オフを切り替える。スライダーに
数字は出さず (以前の `0–100%` の数値表示はやめた)、音量の数値は
スライダーとスピーカーボタンのツールチップ (ホバー表示) で見る。
ステータスバー自体は一列で、左端にチャンネル操作群
(|◀◀・■/▶・▶▶|・⛶)、右端に音量、中央にサービス名・番組名・状態を
置く。番組の説明文とファイル再生の注記は状態表示のツールチップに
移し、ショートカットの直書き表示 (以前の「F11: 全画面」) は ⛶
ボタンのツールチップに移した。
設定は `channels.toml` の `volume` (0.0–1.0、既定 1.0) / `muted` (既定
false) に保存され (`Config::save_volume`、行単位の書換え、正規表現なし)、
次回起動時に復元される。書き戻しはドラッグ終了時とミュート切替時に行う
(ドラッグ中の毎ティックでは書かない)。

実装方式はプレイヤー側の音量で、PipeWire のアプリ別音量 (wpctl / pw-cli)
は不採用。理由:

- ワンセグの音は tvjp 自身の cpal 出力 (`src/audio.rs`) なので、コールバック
  内でサンプルにゲインを掛けるのが最も直接で確実。PipeWire の sink-input
  の ID 照合も、スライダーの毎ティックでの wpctl 起動も要らない。
  `AudioOutput` が `VolumeGain` (共有の AtomicU32/AtomicBool) を持ち、
  コールバックは呼び出しごとに1回だけゲインを読む (ミュート時は 0.0)。
- Web の音はページのメイン `<video>` の `volume` / `muted` で、FFI の
  `tvjp_play_volume` / `tvjp_play_mute` と同じ手口 (選択規則も同じ:
  100x100px 超で最大の video)。`ChromeBackend::set_video_volume` (同期)
  と `set_video_volume_async` (GUI 用: ブロッキング eval を別スレッドで
  行い、結果をチャンネルで返す) を `src/chrome.rs` に追加した。GUI は
  チャンネル開始時とスライダー/ミュート変更時に dirty フラグを立て、
  `poll_web_volume` が 1 秒間隔・最大 20 回まで再試行する。返された video
  状態が要求と一致したら dirty を消す。再試行が必要な理由は2つ: ページに
  まだ video が無いことがあることと、プレイヤー駆動が `play()` 解決の
  約 500ms 後に一度 unmute するため、早すぎるミュート適用は打ち消される
  こと。プレイヤーが自分の音量を再適用し続ける場合は 20 回で諦めて
  ステータス行に「音量の反映に失敗しました」と出す。
- PipeWire 側は Chrome の sink-input を名前で照合するのが壊れやすく、
  wpctl が無い環境ではフォールバックも要るため、堅い方として選ばなかった。
  この方式では `wpctl get-volume` の sink 音量は変わらないのが期待結果
  (変わるのは video 要素の音量と cpal のゲイン)。確認は video.volume の
  読戻しとゲインの単体テスト、PipeWire モニタ録音の RMS 比較で行う。
- CEF / Servo バックエンドには音量の経路が無い (CEF は既定ビルドでは
  コンパイルされず、Servo は別ウィンドウで IPC が無い) ため、その
  チャンネルでは値は保存されるだけで反映されない。
- デバッグ状態ファイル (`TVJP_DEBUG_STATE`) に `volume` / `muted` を
  追加した (スクリーンショットなしでスライダーの反映を確認できる)。

## Webチャンネル (インターネットTV・ライブ配信)

画面上部の「Web:」行から選ぶ。すべての Web チャンネルは実 Google Chrome
(selenium-chrome バックエンド) で開く。Chrome は別ウィンドウだが、
`--app` モードで装飾を消し、親ウィンドウの移動・リサイズに合わせて
タイル領域にぴったり重ねるので、見た目上はタイルに埋め込まれている
ように見える (詳細は下記)。操作 (再生・ログイン) は Chrome の
ウィンドウで行い、映像と音声は Chrome のウィンドウから出る。音量は
画面下部のステータスバーでも変えられる (「音量」を参照)。
CEF (Chromium) のオフスクリーン描画をタイル内に表示するバックエンドと
Servo バックエンドは、コードは残してあるが既定のビルドではコンパイル
されない (Cargo の `cef` / `servo` feature で opt-in。
`channels.toml` の `[[web]]` の `backend` で選べる。`backend` を
省略した場合の既定は、CEF ありのビルドでは `cef`、CEF なしのビルド
では `selenium-chrome`)。CEF の場合はマウス/キーボード操作もページに
渡し (再生ボタンのクリック、スクロール、検索ボックスへの文字入力など)、
音声は CEF から PCM を受け取りワンセグと同じ cpal 出力から出す。映像と
音声の同期は Chromium 内で行われる。CEF / Servo を指定したチャンネル
を CEF / Servo なしのビルドで選ぶと「このビルドでは無効化されています」
と表示される。

`channels.toml` の `[[web]]` に一覧がある (143エントリ。ライブページ優先: 8サービス + ABEMA 61チャンネル + Rチャンネル 58チャンネル):

| チャンネル | URL | ログイン | DRM (Widevine) | 確認結果 (2026-12-15, Xvfb) |
| --- | --- | --- | --- | --- |
| Rチャンネル (58チャンネル) | https://channel.rakuten.co.jp/tv?channel=<id> | 不要 | なし | selenium-chrome バックエンド。チャンネル単位のエントリ (58ch、2026-12-17、バックエンド API)。トップページへのエントリは削除した (2026-12-17)。読み込みが重いためページ load 戦略は eager (DOMContentLoaded) にしている (2026-12-17: normal だと goto が 45 秒タイムアウトし、画面追従と切替が止まった) |
| TVer ライブ | https://tver.jp/live/ | 不要 | あり | selenium-chrome バックエンド。ライブ一覧ページ表示可 (各局のタブ、リアルタイム、配信予定の番組)。エピソードページで本編の DRM 動画が再生される (blob, 1280x720, currentTime が進む。15 秒のプリロール広告の後に本編)。ライブ番組の再生は DRM テストで確認 (下記「検証」参照) |
| ABEMA (61チャンネル) | https://abema.tv/now-on-air/<id> | 不要 | あり | selenium-chrome バックエンド。チャンネル単位のエントリ (2026-12-19 は 61ch。`https://abema.tv/timetable` の「チャンネル別」から取得)。編成は頻繁に変わるため、将来の更新が必要になる可能性がある。ABEMA NEWS チャンネルで DRM 再生を確認 (DRM テスト)。トップページのエントリは削除した。チャンネル名は短くしてある (「チャンネル」を除く) |
| YouTube Live | https://www.youtube.com/channel/UC4R8DWoMoI7CAwX8_LjQHig/livetab | 不要 | なし | selenium-chrome バックエンド。チャンネルのライブタブ (ライブ配信の一覧)。旧 `/feed/live` は空の応答だったため 2026-12-18 に変更。ニュースは「チャンネル更新」でチャンネルごとに展開する (2026-12-18 に 12ch) |
| NHK ONE（NHK G） | https://www.web.nhk/tv/g1 | 要 (アカウント登録) | あり | selenium-chrome バックエンド。ページ表示可 (G 総合、現在放送中)。「ご利用にあたって」の確認はドライバが自動で行い、<video> が現れる (2026-12-18)。ドライバは動画上のポスター (オーバーレイ) を実マウスクリックしてプレイヤーを起動する (2026-12-18)。ドライバの経路でログインなしに再生され、全画面化もできた (2026-12-18 16:32、fullscreen=true)。全画面ボタンは aria-label を持たず見える文字だけが「全画面表示」のため、ドライバの aria-label セレクタは一致しないが、CSS コンテナ充填のフォールバックで全画面化できる。ニュース番組は Widevine ライセンスが必要で、ログインなしではストリームが復号されず再生されない場合がある。再生にはログインが必要 (利用者の作業)。EME は解決する。CEF では再生不可 (下記) |
| NHK ONE（NHK E） | https://www.web.nhk/tv/e1 | 要 (アカウント登録) | あり | selenium-chrome バックエンド。ページ表示可 (Eテレ、現在放送中)。NHK G と同じく確認はドライバが自動で行い、ポスターをクリックしてプレイヤーを起動する (2026-12-18)。視聴無料の番組はログインなしで再生される (みたてるふぉーぜで確認、2026-12-18)。ドライバの経路でもログインなしに再生され、全画面化もできた (2026-12-18 16:32、fullscreen=true)。全画面ボタンは aria-label を持たないが、CSS コンテナ充填のフォールバックで全画面化できる。ライセンスが必要な番組はログインが必要。EME は解決する |
| TBS FREE | https://cu.tbs.co.jp/playlist/simul | 不要 | なし | selenium-chrome バックエンド。同時配信 (ライブ) ページ表示可 (TBS FREE ヘッダ、Live/Stream タブ、「LIVE 配信中」バッジ)。新 URL (利用者から教えてもらったもの) で確認 |
| ニコニコ生放送 | https://live.nicovideo.jp/ | 不要 (コメント等は要) | なし | selenium-chrome バックエンド。ページ表示可 (ヘッダ、検索、放送するボタン、トップナビ)。ライブ一覧ページ |
| Twitch | https://www.twitch.tv/ | 不要 | なし | selenium-chrome バックエンドで再生可。フロントページ表示可 (ライブバッジ付きの配信)。CEF ではエラー #4000 (H.264 なし)。Servo バックエンドは実装済みだが非採用 (下記) |

- **サイトごとの User-Agent 偽装** (`channels.toml` の `[[web]]` の
  `user_agent`)。プリセットは `windows-chrome` (このエンジンの UA
  (実測: `Mozilla/5.0 (X11; Linux x86_64) ... Chrome/158.0.0.0 ...`)
  のプラットフォーム部分だけを Windows 11 + Chrome に置き換えたもの)、
  `android-chrome` (同じく Android の Chrome として送るもの。
  プラットフォーム部分を `(Linux; Android 10; K)` に置き換え `Mobile`
  を付ける。Chrome 110 以来の削減済み・固定値で、実機の Android
  バージョンや機種名は入らない。Chrome のバージョンはエンジンの実測値
  のまま)、`iphone-safari` (iPhone の Safari として送るもの。
  `Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X)
  AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148
  Safari/604.1`。エンジンの UA からは導出できないため、Safari 26 の
  実際の文字列を定数として記録してある。Safari の進版で古くなる可能性
  がある)。いずれもリクエスト単位の `User-Agent` ヘッダ上書きで、
  `navigator.userAgent` (JS 側) は変わらない。フル文字列のリテラル指定
  も可。既定は偽装なしで、どのサイトにもモバイルプリセットは適用して
  いない。モバイルの UA ではサイトがモバイル版レイアウトを返す。
  2026-12-15 に繋がらなかった 5 サイトで再確認したが、UA 偽装で直った
  サイトはなかった (原因は DRM / H.264 不足で、UA ブロックではない)。
  NHK ONE だけ `windows-chrome` を残してある (「このブラウザでは
  再生できません」が表示されなくなったため。ただしアカウント登録
  モーダルと DRM が残り、再生は不可)。偽装が実際に送られていることは
  httpbin.org/user-agent で確認済み (3 プリセットとも)。
- **すべての Web チャンネルは実 Chrome (Selenium) で見る** (`channels.toml` の
  `[[web]]` の `backend = "selenium-chrome"`。全143エントリ。2026-12-15 に
  CEF から切り替えた。CEF / Servo はフォールバックとして残す)。
  tvjp が chromedriver を子プロセスで起動し、thirtyfour クレートで
  実 Chrome を駆動する。Chrome は別ウィンドウで開くが、見た目上は
  egui タイルに埋め込まれているようにする: `--app=<URL>` モード
  (タブ・アドレスバーなし) で起動し、X11 の `_MOTIF_WM_HINTS` で
  ウィンドウ装飾 (タイトルバー・枠) を消し、親ウィンドウの移動・
  リサイズに合わせて Chrome ウィンドウをタイル領域にぴったり重ねる
  (タイルの画面上の位置は `ViewportInfo::inner_rect` + タイルの
  ウィンドウ内位置から計算。Chrome ウィンドウには `WM_TRANSIENT_FOR`
  で親を指す transient を設定してあり、WM が Chrome を親の上に保つ。
  500 ms ごとの tick でも再適用し、ウィンドウ発見時・Follow 受信時には
  即座に適用する (2026-12-15 の修正)。親をドラッグしても Chrome は
  下に隠れない)。切り替え時の堅牢化 (2026-12-18): セッション再起動
  (UA 変更) 時に旧ブラウザがまだ終了していないと discovery が旧ウィ
  ンドウを拾うことがあるため、子プロセスを起動時刻の新しい順に試す。
  追跡中のウィンドウが死んでいたら忘れて再 discovery する。ナビゲー
  ション完了後にもタイル rect とスタッキングを再適用する。タイル自体には
  「Chromeで再生中（タイルに表示）」と表示される (Chrome が出ない
  場合の予備表示)。
  tvjp が終了するときは、tvjp が起動した chromedriver と
  その Chrome だけを確実に終了する (2026-12-18 の修正)。chromedriver
  は専用のプロセスグループのリーダーとして起動し、終了時にはその
  グループ全体に SIGTERM (猶予 2 秒後に SIGKILL) を送るので、Chrome
  本体とその子プロセスも残らない。ユーザーが自分で開いた Chrome は
  別のプロセスグループ・別のプロセスツリーに属するため、決して終了
  しない。終了時に chromedriver が応答しなくても、セッション終了は
  10 秒で打ち切ってからグループ終了に進むため、tvjp が終了処理
  で止まることはない。チャンネル切り替えでセッションを再起動する際
  (UA 変更時) も、旧セッションの Chrome 子プロセスを終了してから新
  セッションを作る。なお SIGKILL では終了処理が走らないため、その
  場合に残ったプロセスは手動で終了する必要がある。
  映像と音声は Chrome のウィンドウから出る。音声はシステムの音声出力
  (PulseAudio 等) 経由で、ワンセグの cpal 経路は使わない。ログインは
  Chrome のウィンドウの中で行い、Cookie は `~/.cache/tvjp/chrome`
  に保存される (CEF の `~/.cache/tvjp/cef` とは別。旧プロファイル
  `~/.cache/tv-viewer/chrome` / `~/.cache/tv-viewer/cef` があり新プロファイルが
  なければ、旧プロファイルを使う)。
- **Web チャンネルは自動再生し、動画はウィンドウ内で全画面になる**。
  チャンネルに切り替えると、Rust 側のプレイヤードライバ (drive_player)
  がページのプレイヤー自体を操作する。以前は JavaScript で動画要素に
  直接 play() し、動画だけを CSS で広げていたが、各サービスでうまく
  動かなかった (プレイヤーのボタンが使えなくなる、TVer の play() が
  AbortError になる、Rチャンネルがすぐ止まるなど) ため、ボタンを
  使う方法に変えた (2026-12-18)。手順: (1) オーバーレイを閉じる
  (Rチャンネルの「ログインせずに今すぐ見る」(次へ)、ABEMA の無料視聴
  アンケートとオンボーディングモーダル)。(2) 再生はプレイヤーの再生
  ボタンを WebDriver のクリックで押す (信頼できるユーザー操作なので
  音声付き再生ができる)。ボタンは動画にマウスをホバーしないと表示
  されないことがあるため、クリック前に必ず動画上にマウスを移動させる
  (中心と下端の 2 回。同じ位置への移動では mousemove が発生しない
  ため)。ボタンが無い場合は動画自体のクリック、それでもダメなら
  ミュート再生 + ミュート解除 (フォールバック)。(3) ミュート解除も
  プレイヤーのボタンで (ホバーしてから)。(4) サイドバーがあれば閉じる。
  (5) 全画面はプレイヤーの全画面化ボタンを押す。ボタンがモニター全体
  の全画面 (Fullscreen API) を呼ぶ場合はそれを抜けて、代わりに
  プレイヤーのコンテナを CSS でウィンドウいっぱいに広げる (video +
  コントロールが一緒に来る)。これは**ウィンドウ内**の全画面で、Chrome
  ウィンドウ自体は通常のウィンドウのままタイルに追従する。OS レベル
  の全画面化ではない。コンテナは `<body>` の直接の子に移動する
  (ページの中だとサイトのヘッダが重ね順で上に来て、動画の上にヘッダが
  表示されてしまうため。Twitch で確認)。祖先の transform / filter /
  contain は解除する (Twitch のカルーセル)。ポーラーはページの寿命
  いっぱい動き、動画の差し替え・スタイルのリセット・コンテナの移動に
  も追従して広げ直す。最後に Escape を押して、遅れて出るポップアップ
  (Rチャンネルのキャンペーンモーダル、30 秒ほどで出る。中身は別オリジン
  の iframe で、トップ文書からは閉じるボタンが押せない) を閉じる。
  サービスごとのボタン: Rチャンネルは自動再生 (再生ボタンは無い。
  全画面ボタンは次へ + ミュート解除の後に出る)。TVer は
  `button[aria-label="再生"]` (ポスター全体がボタン)、サイドバーは
  「メニューを閉じる」、全画面ボタンは無いので CSS で広げる。ABEMA は
  自動再生 (アンケート回答でプレイヤーが作り直されるため、動画にデータ
  が来るまで待ってから操作し、再生開始を最大 60 秒待つ。その間に
  play() を定期的に再試行する。アンケート無しなら 9 秒ほどで再生が
  始まる)。ウェルカムモーダルは再生を止めるため、ポーラーが「あとで」
  を押して閉じる (起動中のみ。起動後はユーザーの操作に任せる)。
  TBS FREE は `button[aria-label="Play Video"]`、全画面ボタン
  はホバーしても WebDriver から操作できないため CSS で広げる。Twitch は
  自動再生、サイドバーは「サイドナビを折りたたむ」、全画面ボタンは
  Fullscreen API を呼ぶため CSS で広げる。ミュート解除は
  `button[aria-label*="ミュート"]` (ラベルは状態で変わる。ミュート時
  は「ミュート解除（m）」。JS で muted=false にしてもプレイヤーが
  戻すため、ボタンで解除するしかない)。ページが起動直後に動画を
  止めてしまった場合 (Rチャンネルが数秒で止める) は、ユーザー操作が
  無ければ起動後 30 秒以内・最大 3 回まで再開を試みる。ライブ配信で
  再生位置がライブエッジから遅れて固まった場合は、バッファ末端
  (ライブエッジ) にシークしてから再生する (seekable.end は Infinity
  になるため使わない。誤って 2^32 にシークすると動画が止まる)。
  ユーザーが一時停止してもドライバが勝手に再開しない。各サービス
  1 チャンネルずつで検証 (Rチャンネル、ABEMA NEWS、TBS FREE、Twitch
  で再生＋全画面を確認。TVer ライブは番組が同時配信される時間帯のみ
  動画があり、その場合は再生＋全画面を確認。YouTube Live ハブ、
  ニコニコ生放送一覧、NHK ONE (ログイン壁) は動画が無いため報告のみ)。
  サイトごとの `user_agent` も Chrome 側に適用される
  (ChromeOptions の `--user-agent`。CEF のヘッダ上書きと違い、
  `navigator.userAgent` (JS 側) も変わる)。Web チャンネルから離れると
  きやアプリ終了時には Chrome をきちんと閉じる (Web チャンネル同士の
  切替では Chrome を使い回す)。親ウィンドウを最小化すると Chrome
  ウィンドウも隠れ、復帰すると再表示される (ドライバスレッドが
  500 ms ごとに親の状態を X11 で確認。別ワークスペースに移った
  場合も同様に隠れる)。
  制限: この方式は X11 限定。Wayland では下の Embedded Wayland
  Server を使う (`wayland` feature が既定で有効 (0.6.0 から)。`--no-default-features`
  のビルドでは Wayland で連動しない)。フォーカスは親と Chrome で別々
  (Chrome 側をクリックすると Chrome にフォーカスが移る)。速い
  ドラッグでは Chrome が一瞬遅れて追従する。装飾除去は xfwm4 で
  確認済み (プロパティの型を `_MOTIF_WM_HINTS` アトムにしないと
  xfwm4 は無視する。実装は `src/xwin.rs`、std のみで X11 プロト
  コルを直接話す)。
- **Wayland では Embedded Wayland Server で Chrome をタイルに埋め込む**
  (2026-12-19, `wayland` feature。0.6.0 から既定で有効。問題2の対応)。Wayland では X11 の
  ウィンドウ操作が使えないため、tvjp 自身が最小限の Wayland サーバに
  なる (godot_wayland を参考にした方式。Godot 内に Wayland サーバを
  埋め込むモジュールと同様の発想で、tvjp 内にサーバを埋め込み、Chrome
  をそのクライアントとして起動して描画を egui のタイルに合成する)。
  実装は `src/wayland_embed.rs` (wayland-server 0.31 +
  wayland-protocols 0.32 + xkbcommon。smithay は使っていない — 最小限
  のプロトコルだけなら wayland-server の直接実装で足り、依存関係と
  ビルド時間を抑えられるため)。提供するプロトコル: wl_compositor、
  wl_shm、zwp_linux_dmabuf_v1 (2026-12-26、Phase B。後述)、wl_output、
  wl_seat (ポインタ + キーボード)、xdg_shell、
  wl_subcompositor、wl_data_device_manager (スタブ。クリップボード /
  ドラッグ&ドロップは未実装)。
  Chrome の起動: chromedriver に `WAYLAND_DISPLAY=<tvjp-wayland-<pid>>`
  と `XDG_RUNTIME_DIR` を渡し、Chrome に `--ozone-platform=wayland`
  を付ける (chromedriver 経由の起動時に環境変数・引数を渡す。`--app`
  と `--window-size` は X11 方式と同じ)。ソケットは
  `$XDG_RUNTIME_DIR/tvjp-wayland-<pid>` (XDG_RUNTIME_DIR が無い場合
  (SSH 経由の起動など) は `/run/user/<uid>` にフォールバック)。
  合成: Chrome の wl_surface のバッファを読み、RGBA に変換して
  `web` テクスチャ (CEF と同じスロット) としてタイルに表示する。
  dmabuf バッファは surfaceless EGL 経由で読み戻し、shm バッファは
  プールを mmap して読む (dmabuf の節を参照)。
  フレームは toplevel サーフェス (とそのサブサーフェス。親のフレーム
  にブリット) のものだけを採用し、カーソル用の 24x24 サーフェスなど
  は採用しない。xdg_toplevel.configure でタイルのサイズを Chrome に
  伝え、リサイズに追従する。タイルにはアスペクト比を保ってフィットさせる。
  dmabuf (2026-12-26、Phase B): フレーム遅れ測定 (次節) で平均
  22〜23ms の高遅れモードが出たため、Chrome が GPU バッファを使う経路
  を追加した。サーバーは zwp_linux_dmabuf_v1 バージョン 4 を提供する。
  v4 で bind したクライアントには format / modifier イベントは送らず、
  get_default_feedback / get_surface_feedback に対して main_device +
  format_table + tranche (1 tranche) + done を送る。デバイスは
  /dev/dri/renderD128 の dev_t。広告するフォーマットは ARGB8888 /
  XRGB8888 × LINEAR / I915 X-tiled / INVALID。NV12 等のマルチプレーン
  YUV は広告しない (シェーダ変換が要るため。Chrome の toplevel は RGB
  なので不要)。create / create_immed は単一プレーン・広告済み
  フォーマット+モディファイア・正の寸法・非インターレースのみ受け付け、
  それ以外は failed イベントを返して Chrome を shm にフォールバック
  させる (クライアントを kill しない)。取り込みは DmabufReader
  (src/wayland_embed.rs): libEGL / libGLESv2 を libloading で開き
  (リンク時依存なし。無ければ dmabuf を拒否して shm に戻る)、
  surfaceless EGL コンテキストで EGLImage として import し FBO 経由で
  glReadPixels して CPU の RGBA に戻す。GBM mmap は使わない (X-tiled
  バッファは CPU から読めないため)。wgpu のデバイスは eframe 内にあり
  サーバーから触れないため、wgpu への直接 import はしていない (既存の
  Frame → egui テクスチャの経路をそのまま使う)。y_invert フラグが
  立っているバッファだけ上下反転する (FBO 読み戻しはメモリ順を返すため、
  通常バッファは反転不要。逆にしていた初期版ではプローブのデコードが
  全滅した)。診断: EmbeddedServer::buffer_stats() が dmabuf / shm
  フレーム数・import 失敗数・create 拒否数・最終エラー理由を返し、
  プローブが FRAMELAG buffers 行で出す。
  フレーム遅れプローブ (2026-12-26、Phase A/B):
  `tests/frame_lag_probe.html` (rAF カウンタ。フレーム番号を 12 個の
  on/off ブロック + 色ストリップにも符号化し、OCR なしで画素から読める)
  と ignore 付きプローブ `probe_frame_lag_20s` (src/wayland_embed.rs
  内)。実 Chrome を埋め込みサーバー経由で開き、frame_serial() を約
  1ms 間隔でポーリングして提示済みバッファからフレーム番号をデコードし、
  ページの履歴と照合して遅れ (ms・フレーム数) を出す。WebDriver の
  スクリーンショットは使わない (提示経路を測れないため)。判定閾値は
  Phase A では平均 > 25ms または p95 > 50ms だったが、緩すぎるとの指摘
  を受け Phase B で平均 > 16.7ms または p95 > 33.4ms に厳しくした
  (60Hz で 1 フレーム分の遅れを「遅れあり」とする)。Phase A (before、
  shm、6 回 × 20 秒、1280x720): 平均 7.2 / 7.3 / 22.2 / 7.4 / 23.2 /
  23.3ms、二峰性 (約 7ms と約 22〜23ms。Chrome の BeginFrame 位相に
  よる 1 フレーム分のパイプライン位相差と判断)。Phase B (after、
  dmabuf、6 回 × 20 秒、静かな状態: 開始時 loadavg 0.91、run 終了時
  1 分 loadavg 2.75〜5.56): 平均 27.3 / 27.4 / 27.2 / 26.6 / 27.0 /
  26.9ms (平均 27.1ms)、p95 32.4 / 32.5 / 32.6 / 31.5 / 32.4 /
  31.9ms、表示 fps 56.5〜56.9、ページ fps 57。二峰性は消えたが、遅れは
  改善せず、むしろ全ランが高遅れモード (~1.55 フレーム) に固定された
  (新閾値では全ラン LAG PRESENT)。dmabuf 化でバッファ輸送は速くなった
  はずだが、遅れの主因は別にある — 別調査で GUI の logic()+draw 周期
  が約 25ms (~39Hz) と判明しており、提示までの 1 サイクル分がここで
  決まる可能性が高い。EGL 読み戻しが commit 時に同期で入ることも
  1 段増やしている疑いがある。dmabuf の価値は遅れの改善ではなく、
  Chrome が GPU バッファを使うようになったこと (shm コピー経路の
  削減) と、遅れの安定化にある。遅れ自体の改善は GUI 側の描画周期の
  短縮 (dmabuf 直結・部分更新等) が次の課題。
  dmabuf パススルー (2026-12-31): 上の「dmabuf 直結」を実装した。
  Embedded Wayland Server は toplevel の dmabuf commit を EGL 読み戻
  しせず、記述子 (`DmabufDesc`：fd を dup したプレーン記述・寸法・
  フォーマット・y_invert) として公開する (`set_passthrough_consumer`
  が有効な間のみ。無効なら従来の同期 EGL 読み戻し)。GUI は新しい
  ホスト側クライアント (`src/wayland_host.rs`) でホストの
  zwp_linux_dmabuf_v1 (v4 必須)・wl_subcompositor・wp_viewporter に
  接続し、記述子をホスト wl_buffer に import して tvjp ウィンドウの
  wl_subsurface に attach する (viewport でタイル矩形に合わせる)。
  サーバー側はコンポジットも CPU コピーもせず、web タイルの egui
  テクスチャアップロードもなくなる。ホストが提示し終えたバッファは
  `release_presented(serial)` で Chrome に返す (frame callback の
  done は commit 時に即送る。提示まで遅らせると Chrome の BeginFrame
  ペーシングが止まる)。提示済み serial より古い未提示 serial も同時
  に解放する (プローブは約 1ms 間隔で最新記述子だけをデコードする
  ため、中間 serial を放置すると Chrome の 3 バッファプールが詰ま
  る)。未解放ホルダの上限は 2。フォールバック：`TVJP_DMABUF_
  PASSTHROUGH=0`、ホストが linux-dmabuf v4 を出さない場合、present
  失敗時。`latest_frame()` は記述子を呼び出し元スレッドで遅延読み
  戻しするので、フォールバックとプローブは従来通り動く。wl_shm
  クライアントは dmabuf がないため従来通りテクスチャ。1seg タイルは
  従来通り egui テクスチャ (web タイルのみパススルー)。サブサーフェ
  スには空の input region を設定し、クリック／ホバーを親 (egui) に
  通す。プローブ (6 回 × 20 秒、低負荷)：before (読み戻し) 平均
  24.7/24.3/24.3ms、after (パススルー) 平均 21.4〜21.8ms、p95
  23.8〜24.5ms、表示 fps 57.1 — 約 3ms 改善。ただし厳しい閾値では
  全ラン LAG PRESENT のままで、残る ~21ms は GUI の描画周期・パイ
  プライン遅延。GUI 確認 (nested weston＋cage、v4)：パススルーで
  動画が正しいサイズ・位置に表示され、F11 フルスクリーン切替でサブ
  サーフェスも追従。クリックはパススルー経由では未検証 (cage を
  weston 内で動かす環境ではポインタ入力がクライアントに届かず、
  フォールバックでも UI のクリックが効かないため。weston 直結の
  フォールバックではクリック動作を確認。実デスクトップで要確認)。

  パススルー遅延のフレーム単位計測 (2027-01-01)：パススルー化で ~3ms
  しか改善せず ~21ms が残ったため、記述子→表示までの各段階をフレーム
  単位で測る計測機能を追加した (新規 `src/passthrough_trace.rs`、
  `TVJP_PASSTHROUGH_TRACE` で ON/OFF。`1` で既定パス
  `~/.local/share/tvjp/passthrough-trace.csv`、それ以外の値はパス
  として使う。既定は off)。イベント A〜F (descriptor_received、
  buffer_create_sent、buffer_created、created_polled、
  surface_committed、frame_presented) を frame_id (= buffer_id =
  descriptor serial) ごとに CSV に記録し、終了時に区間ごとの
  average / median / p90 / p95 / p99 / min / max と件数を
  `<csv>.stats.txt` に出す。F はホストの `wp_presentation`
  feedback で測る (presented / discarded を区別。feedback 要求は
  commit の直前に serial をユーザーデータとして送る。feedback
  オブジェクトは presented / discarded が destructor イベントの
  ため自動破棄され、クライアント側の destroy は不要・存在しない)。
  presentation clock は `clock_id` イベントで確認し、
  CLOCK_MONOTONIC (1)・MONOTONIC_RAW (4)・BOOTTIME (7) に対応
  (weston は 4 を出す。Mutter は 1)。それ以外の時計では F は欠損
  (presented 扱いのまま F・EF・AF は空)。wp_presentation が無い
  ホストでは release を表示の証拠として `no-feedback` で確定する。
  計測だけの変更で、パススルー動作・buffer copy・同期・スレッド
  所有・lifetime は不変。Tracy (`instrument` feature) とは別で、
  feature ではなく環境変数による実行時 ON/OFF (off なら1回の
  Option チェックのみ)。
  測定結果 (nested weston headless + GL renderer + frame-lag ページ、
  45 秒、2293 フレーム)：presented 1627、discarded 7、dropped 658
  (Chrome ~55fps に対し GUI ~39Hz のため約 29% は転送前に supersede)、
  failed / timed-out 0。AB 平均 9.4ms (GUI ポーリングの位相待ち)、
  BC 平均 0.24ms、CD 平均 25.1ms (p95 25.8ms)、DE 平均 0.03ms、
  EF 平均 41.3ms (p95 41.7ms)、AF 平均 76.0ms。CD が GUI の1周期
  分あるのは構造的で、update() 内で poll_created が present より
  先に走るため、present したフレームの created は次の update の
  poll まで拾われない。EF はホストコンポジタのパイプライン深さ
  (weston headless GL で ~41ms と安定)。AF の内訳は EF 54%・CD 33%・
  AB 12%・BC/DE は無視できる。なお frame-lag プローブの 21.6ms は
  Chrome→記述子公開までの遅れで、ホスト側の提示 (CD+EF) を含まない
  ため、目に見える遅れはこちらの ~76ms が近い。性能改善は今回の
  範囲外 (計測のみ)。
  計測コード (2026-12-26、instrument feature、Tracy)：
  GUI の logic()+draw 周期 (~25ms) の内訳を測るため、`instrument`
  feature を追加した (`cargo build --features instrument` で有効化。
  既定ビルドは不変で tracy-client はコンパイルされない)。zone は
  logic / drain_events / tex_upload / chrome / ui で、frame_mark が
  1 GUI フレームを区切る。`tracy-capture -o out.tracy -a 127.0.0.1
  -s 35` で取得し `tracy-csvexport` で zone ごとの平均・最小・最大を
  出す (src/instrument.rs 参照。`zone!` は同一スコープで 2 回使わない
  こと)。測定結果 (nested weston + frame-lag ページ、loadavg ~12、
  2 回)：tex_upload 平均 7.1 / 7.5ms が最大の zone で logic (平均
  7.9 / 9.3ms) の大半を占める。ui 平均 2.0 / 3.7ms、chrome 0.045ms、
  drain_events 0.005ms は小さい。logic+ui 以外の時間 (wgpu present /
  vsync 待ち + eframe の待ち) は 1 フレームあたり約 14〜22ms。perf
  record では CPU の約 45% が RGBA→ColorImage 変換
  (from_rgba_unmultiplied) と memmove / memset (RGBA clone とサーバー側の
  コピー) で、テクスチャ経路が CPU の主因である。Tracy を選んだ理由は、
  壁時間の zone 区間が求める内訳そのもので、present / vsync 待ちは CPU
  ではなく壁時間で決まるため perf のサンプリングだけでは帰属できないこと、
  および Tracy は sysctl 設定に依存せず feature だけで動くこと。perf
  events は kernel.perf_event_paranoid=1 (2026-12-26 に設定) で
  自プロセスの stat / record / perf_event_open が使えるようになったが、
  永続化の設定ファイルはなく再起動で既定値に戻る。Tracy のオーバーヘッドは
  小さい (logic 周期は instrument あり ~31.6Hz・なし ~32.4Hz、約 2% で
  誤差範囲。ベースライン 39.4Hz との差は負荷によるもの)。
  (2026-12-19 の修正。実機フィードバックの 3 件。
  (a) マウスのズレ: 原因は座標変換ではなく Chrome 自身のウィンドウ装飾
  だった。--app モードの Chrome は configure したサイズの周囲に装飾
  (左右 16px、上部 34px、下部 8px) を付けて 32x42 px 大きいサーフェスに
  なり、ビューポート原点が (16, 34) ずれるためクリックが外れていた
  (実測: サーフェス 1312x762 に対し configure 1280x720。タイル→
  サーフェス変換自体は正しかった)。
  (b) キーボードが効かない: 原因はフォーカス不足ではなくキーコードの
  二重 +8 だった。wl_keyboard は生の evdev コードを送り、+8 するのは
  クライアント側 (Wayland Book) のため、従来の evdev+8 送信では Chrome
  がさらに +8 して A→L のようにずれていた。
  (c) Chrome レベルの全画面化: 埋め込みサーバが toplevel を最初から
  全画面状態で configure する (クライアントの set/unset_fullscreen は
  その後も尊重するため F11 での出入りが可能)。Chrome 起動引数の変更は
  不要。全画面化で Chrome の装飾が消え、サーフェスが configure サイズと
  一致するため (a) のズレも同時に解消される。ただし Chrome 側で全画面を
  解除すると装飾が復活し、タイル→サーフェス変換は surface==viewport を
  前提としているためクリックが (16, 34) ずれる (既知の制限)。
  あわせて configure に Activated 状態を含め、キーマップの memfd を
  再バインド時に先頭へ巻き戻すようにした。wl_keyboard.enter は最初の
  入力時に遅延送信する (configure 時に即送ると Chrome に無視され、以後
  キーが一切届かなくなることをプローブで確認)。
  2026-12-19 の追記 (実機でまだズレが目立つ、~14:18 JST のフィードバック)。
  原因はさらに 2 つあった。(1) `follow_chrome` (`src/app.rs`) がタイルの
  画面上の位置 (`ViewportInfo::inner_rect`) を要求してからサイズを決めて
  いたが、Wayland では winit の `inner_position()` が失敗して `inner_rect`
  が None になる (egui-winit 0.38 のソースで確認) ため、`set_size` が一度も
  送られず、サーフェスが 1280x720 の既定のままだった。修正: Wayland 経路
  では `inner_rect` を要求せず、タイルのサイズだけで `set_size` を送る
  (位置は不要。X11 経路は従来通り)。(2) 入力変換が Image の Response
  矩形を使っていたが、`ui.centered_and_justified` が Response 矩形をタイル
  全体に引き伸ばす (main_justify + cross_justify) 一方、egui 0.38 の
  `Image::ui` はテクスチャを要求した 16:9 の `size` にアスペクトフィット
  させて Response 矩形の中央に描く (`allocate_exact_size` が
  `align_size_within_rect(calc_size, response_rect)` を返す) ため、実際の
  描画矩形は Response 矩形より小さく、レターボックス分のズレが出ていた
  (960x518 タイルで描画矩形は 920.9x496.9、オフセット (19.5, 10.5))。
  修正: `web_paint_rect()` (`src/app.rs`) で描画矩形を求め、Wayland への
  入力転送はその矩形を通して変換する。`chrome_tile_rect` (set_size・X11
  配置・デバッグ状態用) は Response 矩形のまま。あわせて、500 ms
  キープアライブによる `set_size` 再送でサイズが変わっていないのに
  configure を送り直していたのをやめた (サイズ変化時のみ
  `needs_configure` を立てる)。
  診断: `TVJP_DEBUG_STATE` の `web_tile` (tile_rect /
  pixels_per_point) と `chrome.embedded_wayland` (target_size /
  configured_size / frame_size / frame_serial / socket_path /
  last_pointer) に加え、`[wl] web tile geometry` デバッグログで Response 矩形 (img_rect) と描画矩形
  (paint_rect)、avail / size / web_size を出す。`[wl] tile->surface
  set_size` / `[wl] resize target` / `[wl] configure` / `[wl] frame size
  now` / `[wl] pointer button` のログも追加。
  2026-12-19 の追加 (項目1: Wayland デバッグ情報):
  `tvjp --diagnostics` にトップレベルの `wayland` セクションを追加
  (feature、WAYLAND_DISPLAY、XDG_SESSION_TYPE、XDG_RUNTIME_DIR、
  ソケットが置かれる runtime_dir、embedded_server_would_run。
  既存フィールドは変更せず追加のみ。`--diagnostics` はサーバを
  起動しないためライブ状態は含まない)。
  ライブ状態を見る専用方法として `tvjp --wayland-status` を追加
  (静的な `wayland` セクション + デバッグ状態ファイルから読んだ
  `live`: debug_state_file、found、gui_running、embedded_wayland、
  web_tile。ファイルが無ければ reason を出す。終了コードは常に 0)。
  ハーネスには `gui-debug.sh wayland` を追加 (外側セッションの
  WAYLAND_DISPLAY / XDG_SESSION_TYPE / XDG_RUNTIME_DIR、ランタイム
  ディレクトリ内の `tvjp-wayland-*` ソケット一覧、
  `tvjp --wayland-status`、デバッグ状態ファイルの要約)。
  `status` にも Wayland 要約を出し、`dump` には
  `wayland-status.json` を追加する。Xvfb 下では Wayland セッション
  が無いため embedded_wayland は無しになるのが期待結果 (X11 経路)。
  Wayland 経路のライブ確認はネストした weston か実機デスクトップで行う。
  検証: ignored のライブ Chrome プローブテスト
  `probe_chrome_tile_size_1324x764` を追加 (`probe_run` をサイズ引数付きに
  一般化)。1324x764 の configure でもフレーム 1324x764・クリック 1:1 着地
  を確認 (PASS)。ネストした weston 上の統合アプリでプローブページを使った
  end-to-end クリック確認: ボタン中心 (200, 330) に画面クリックすると
  ページ (199, 328) に着地 (誤差 -1, -2 px)、タイル端付近 (900, 450)
  では (899, 449) に着地 (誤差 -1, -1 px)。実機デスクトップでの確認は
  未実施 (利用者の作業)。
  検証: ignored のライブ Chrome プローブテスト (probe_chrome_app_mode /
  probe_chrome_start_fullscreen、keymap_inspection。
  `cargo test --release --features wayland probe_ -- --ignored --nocapture
  --test-threads=1`)。実 Chrome を埋め込みサーバのクライアントとして
  起動し、outer==inner==1280x720・フレーム 1280x720、テキストフィールド
  への A/B/O と Shift+A の入力、ボタン中心へのクリック着地を確認
  (両プローブとも PASS)。ネストした weston 上の GUI でも TVer 日テレ系
  のクリック切替とタイルへの全画面表示を確認 (2026-12-19)。)
  入力: タイル上の egui ポインタイベントを
  wl_pointer (motion / button / axis) に、egui::Key を生の evdev
  キーコードに変換して wl_keyboard に送る。
  マウスの戻る・進むボタン (2026-12-19 の修正): egui-winit が winit
  MouseButton::Back / Forward を egui PointerButton::Extra1 /
  Extra2 に変換し、winit の Wayland バックエンドが wl_pointer の
  BTN_BACK (0x116) / BTN_FORWARD (0x115) をそれらに変換するため、
  タイル上の戻る・進むボタンのクリックは Extra1/Extra2 として届く。
  `forward_web_input_wayland` (`src/app.rs`) がこれを BTN_BACK /
  BTN_FORWARD の wl_pointer ボタンイベントとして Chrome に送る
  (左・右・中ボタンと同じ経路。`src/wayland_embed.rs` の
  `pointer_button` / `apply_input` はボタン値をそのまま
  `wl_pointer.button` に渡すため、サーバ側の変換は不要)。
  注意: BTN_FORWARD は 0x115 で、0x117 ではない (0x117 は BTN_TASK。
  linux/input-event-codes.h)。X11 方式では Chrome が別ウィンドウの
  ためボタンは X サーバ経由で直接 Chrome に届き、転送は不要。検証:
  ignored のライブ Chrome プローブテスト `probe_back_forward`
  (2 ページ遷移後に BTN_BACK で前のページに、BTN_FORWARD で次の
  ページに戻ることを確認)。
  修飾キー (Shift / Ctrl / Alt) は wl_keyboard.modifiers で送る。
  キーマップは xkbcommon で "us" レイアウトをコンパイルし、memfd
  経由で渡す。ポインタ・キーボード・出力はクライアントごとに管理する
  (Chrome はブラウザプロセスと GPU プロセスの 2 クライアントで接続
  するため、別クライアントのサーフェスにイベントを送ると
  wayland-backend が panic する)。wl_shm_pool は、バッファが残って
  いる間は破棄後もマッピングを保持する (Chrome はプールを作って
  バッファを作った直後にプールを破棄するため)。フレームコールバック
  (wl_callback.done) は commit ごとに送る (送らないと Chrome が描画
  を止める)。環境判定: `WAYLAND_DISPLAY` が設定されていれば Wayland
  方式 (DISPLAY の有無は見ない。GNOME Wayland では DISPLAY=:1
  (Xwayland) も設定されているため)。`wayland` feature は 0.6.0 から既定で有効
  (`--no-default-features` で外せる。CEF / Servo は引き続きオプトイン)。
  feature なしのビルドでは Wayland 環境でも X11 方式のまま (連動しない)。再生そのものは WebDriver の drive_player が
  行う (X11 方式と同じ)。サーバの起動失敗時は X11 方式にフォール
  バックする (警告ログを出す)。`tvjp --diagnostics` にはトップレベル
  の `wayland` セクションと `backends.embedded_wayland` がある
  (詳細は「デバッグの仕組み」の節)。
  サブサーフェスは wl_subsurface.set_position を追跡し、親フレームへ
  のブリット位置に使う (位置を無視するとポップアップ類が (0,0) に
  出る)。`TVJP_DEBUG_STATE` の `chrome` に `embedded_wayland`
  (ソケット名、接続クライアント数、toplevel のマップ有無) と
  `web_tile` (タイルテクスチャのサイズとフレームシリアル) を追加し、
  ハーネスがスクリーンショットなしでフレームの流れを確認できる。
  検証 (2026-12-19): まずスクラッチのプロトタイプで Chrome
  (example.com) が 1312x762 で約 30 fps 描画され、800x450 への
  リサイズ追従とポインタ・キーボード入力を確認。その後、統合した
  アプリでネストした weston (headless バックエンド、1280x720) 内で
  確認: TVer 日テレ系・ABEMA NEWS・NHK ONE (NHK G) がいずれも
  played=true / soundOn=true / fullscreen=true で再生され、タイル
  テクスチャ (1324x764) のフレームシリアルが進むこと (TVer 1302、
  ABEMA 1395、NHK ONE 1199)、embedded_wayland はクライアント 2
  (ブラウザ + GPU プロセス)・toplevel_mapped=true を確認。ワンセグ
  ch27 も同じ weston 内でライブ再生 (●ロック、320x180、15.0fps、
  NHK携帯G・東京)。X11 側の回帰も Xvfb :101 のハーネスで確認
  (TVer / ABEMA NEWS / NHK ONE が played=true、ワンセグ ch27 が
  ●ロック 15.0fps、スクリーンショットでも確認)。制限: 統合アプリで
  のタイル上のポインタ・キーボード入力の end-to-end 確認は未実施
  (テスト環境に入力注入の手段がないため。キーマップ送信とキーコード
  変換は単体テストで確認済み)。weston-screenshooter は headless /
  wayland バックエンドのどちらでも撮影できなかったため (前者は幅 0
  の assertion、後者は unauthorized)、Wayland 側の目視確認は実機デスクトップで
  行う必要がある。なお、タイルの
  映像はスクリーンショットではなくフレームシリアルと再生フラグで
  確認している (egui への描画は CEF と同じテクスチャ経路)。
  ピクセルパーフェクト (2026-12-19、項目2)。Embedded Wayland Server
  経由の Chrome について「ピクセルパーフェクト」を次の 4 つで定義する。
  (1) サーフェス==タイル 1:1: Chrome に configure するサイズ
  (target / configured) が、タイル矩形の物理ピクセル数
  (tile_rect × pixels_per_point) と常に一致すること。
  (2) 描画 1:1・レターボックスなし: テクスチャの描画矩形
  (paint_rect) がタイル矩形と一致し、描画サイズ (物理ピクセル) が
  テクスチャ (フレーム) サイズと一致すること。
  (3) クリック ±0px: タイル上の点がサーフェス座標
  (点 - タイル左上) × pixels_per_point にそのまま着地すること
  (アスペクトフィットによる換算なし)。
  (4) リサイズ・スケールファクタ変化でも (1)〜(3) が保たれること
  (設定→フレーム→描画の収束で回復する)。
  実装 (`src/app.rs`): Embedded Wayland 経路では 16:9 の `size` への
  収めをやめ、タイル矩形を有効領域全体とした
  (`show_web_video_wayland`)。タイル矩形は物理ピクセルで整数になるよう
  スナップする (`web_tile_rect`: 幅・高さ (ポイント) ×
  pixels_per_point を四捨五入し、ポイントに戻して有効領域の中央に置く。
  余りは片側 1 物理ピクセル未満)。`follow_chrome` はこの矩形から
  `set_size` を送るため (1) が成り立つ (スナップ済みのため round() は
  恒等)。テクスチャのアスペクト比はサーフェス==タイルのためタイルと
  等しく、`fit_to_exact_size` のアスペクトフィットが恒等写像になって
  (2) が成り立つ。入力変換は引き続き `web_paint_rect` を通すが、収束後
  は paint_rect==tile_rect のため (3) は恒等写像になる。リサイズ・
  スケール変化時はタイル矩形が変わって `set_size` が再送され、新しい
  フレームが来ると (2) が回復する (過渡期は旧フレームが数 px
  レターボックスになるが、入力は描画矩形を通すためクリックは正しい)。
  CEF 経路は従来通り 16:9 のタイルのまま (変更なし)。`[wl] web tile
  geometry` ログに `paint_is_tile` (paint_rect==tile_rect か) を追加し、
  1:1 の収束をログで確認できる。
  F11 解除時の (16, 34) ズレ (2026-12-19、項目2): 原因は Chrome の
  クライアントサイド装飾 (CSD)。全画面を解除すると Chrome が configure
  サイズの周囲に装飾 (左右 16px、上部 34px、下部 8px) を描き、
  ビューポート原点が (16, 34) ずれる。対策: 埋め込みサーバが
  zxdg_decoration_manager_v1 (xdg-decoration unstable v1) を提供し、
  toplevel の装飾を常にサーバーサイドモードに configure する
  (`src/wayland_embed.rs`: グローバル提供、get_toplevel_decoration で
  configure(ServerSide) を送る。Chrome が client_side を要求しても
  (set_mode / unset_mode) サーバーサイドを再送する。compositor の
  configure が最終決定)。サーバーサイドモードでは Chrome は装飾を
  描かないため、全画面解除後もサーフェスは configure サイズのままで
  ビューポート原点は (0, 0) のままになる。サーバは装飾自体は描かない
  (タイルには不要)。プローブ `probe_chrome_f11_toggle` で確認: F11
  解除で fullscreen true→false、outer==inner==1280x720、フレーム
  1280x720、ボタン中心へのクリックが (200, 330) に着地。F11 再入で
  fullscreen に戻り同じく確認。
  検証 (2026-12-19): ライブ Chrome プローブ 5 件 PASS
  (probe_chrome_app_mode / probe_chrome_start_fullscreen /
  probe_chrome_tile_size_1324x764 / probe_back_forward /
  probe_chrome_f11_toggle)。ピクセルパターン 1:1 (1px 赤縦線・青横線・
  マゼンタ 3x3・背景白がフレームの同一座標に現れること)、リサイズ後
  (1280x720→960x540、1324x764→1000x600 で inner==フレーム==新サイズ、
  クリック ±0px) を確認。ネストした weston (headless、1280x720) の
  統合アプリで TVer 日テレ系・ABEMA NEWS・NHK ONE がいずれも
  played=true / soundOn=true / fullscreen=true、タイル 960x470 で
  target / configured / frame がいずれも 960x470、paint_is_tile=true
  を確認。X11 回帰 (Xvfb :101): 同じ 3 サービスが played=true /
  soundOn=true / fullscreen=true、ワンセグ ch27 ライブ再生 (●ロック、
  320x180、15.0fps、スクリーンショットでも確認)。実機デスクトップで
  の最終確認は未実施 (利用者の作業)。特に実機のスケールファクタ
  (pixels_per_point が 1.0 以外) での 1:1 はプローブ環境では確認できて
  いない (プローブは ppp=1.0 のサーバ側のみ。アプリ側のスナップは
  ppp によらず成り立つ設計だが、実機での確認が必要)。
- **Servo バックエンドは実装済みだが非採用**。`src/servo.rs` に実装が
  あり、`channels.toml` の `[[web]]` の `backend = "servo"` で選べる (既定のビルドではコンパイルされない。`--features servo` で有効化)。
  プリビルドの servoshell (Servo 0.9.0、nightly) を子プロセスで起動し、
  Twitch をネイティブ HLS (.m3u8) 経由で再生できた (CEF の #4000
  エラーは出ない。フロントページとチャンネルページで確認)。しかし、
  別ウィンドウになること、音が出ないこと、速度が遅いことから採用
  しないことにした (2026-12-15)。Twitch は `selenium-chrome`
  バックエンド (実 Chrome) に戻した。Servo のコードは参考用に残す
  (`src/servo.rs`、`scripts/fetch_servoshell.sh`)。チャンネル切替では
  servoshell を再起動する (URL 変更の IPC が無いため)。Servo チャンネル
  から離れるときやアプリ終了時には servoshell を終了する。
- **Servo には MSE / EME が無い**。`typeof MediaSource` と
  `navigator.requestMediaKeySystemAccess` はどちらも undefined
  (`--enable-experimental-web-platform-features` 付きでも同じ)。
  そのため YouTube Live (MSE/DASH) と Widevine DRM サービス
  (TVer / ABEMA / NHK ONE) は Servo では再生できない。YouTube Live も
  DRM も selenium-chrome (実 Chrome) で見る。
  直接の H.264 MP4 ファイル (`<video src="....mp4">`) は再生できる。
- **servoshell の入手方法**。プリビルドの nightly をダウンロードして
  展開する (`scripts/fetch_servoshell.sh` が `~/.local/share/servo`
  に入れる。手動でも可)。tvjp は `TVJP_SERVOSHELL` (旧 `TV_VIEWER_SERVOSHELL` も読む) →
  `~/.local/bin/servoshell` →
  `~/.local/share/servo/servo/servoshell` → PATH の順で探す。
  GStreamer のコーデックが必要
  (gstreamer1.0-plugins-base/good/bad/ugly、gstreamer1.0-libav)。
  `user_agent` は servoshell の `-u` に渡すが、リテラル文字列と
  `iphone-safari` のみ有効。エンジン由来のプリセット
  (`windows-chrome` / `android-chrome`) は servoshell 自身の UA が
  分からないため無視される (警告を出す)。
- **selenium-chrome バックエンドは Google Chrome では x86_64 Linux でのみ動作する**。
  Google Chrome の Linux 版は公式には x86_64 のみで、32bit 版は廃止済み、
  ARM64 の公式ビルドはない。ARM 機等では Google Chrome の代わりに
  chromium-browser (Chromium) を使うフォールバックがある
  (Chromium には Widevine CDM がないため DRM は再生できない)。
  実行環境が x86_64 であれば Google Chrome が使える。
- **chromedriver はブラウザに合ったものを置くこと**。
  Google Chrome 用は公式のものを使う。Ubuntu 26.04
  の `/usr/bin/chromedriver` は Chromium snap を呼び出すシェルスクリプト
  で、snap のサンドボックス内からは実 Chrome が見えずセッションを作れない
  (`no chrome binary at /usr/bin/google-chrome`)。公式の Chrome for
  Testing から google-chrome と同じメジャーバージョン (159) のものを取る。
  パッチ番号は完全一致しなくてよい
  (実績: Chrome 159.0.8154.58 に対し chromedriver 159.0.8154.59 で動作)。
  tvjp は Google Chrome 用には `TVJP_CHROMEDRIVER` (旧 `TV_VIEWER_CHROMEDRIVER` も読む) →
  `~/.local/bin/chromedriver` → `<実行ファイルのディレクトリ>/../lib/tvjp/chromedriver`
  → `/usr/lib/tvjp/chromedriver` → PATH の順で探し、snap のスタブは PATH
  上にあっても使わない (同梱パスにスタブ状のファイルがあっても使わない)。
  候補はブラウザのメジャーバージョンと照合し、合わないものは使わない
  (起動時に各候補へ `--version` を実行して確認する。`TVJP_CHROMEDRIVER`
  で明示されたものも照合の対象で、合わなければ後続の候補へ進む)。
  どの候補も合わない場合は、Chrome for Testing から合うバージョンを
  `~/.cache/selenium/chromedriver/linux64/<バージョン>/chromedriver`
  (Selenium Manager と同じ配置) にダウンロードして使う。同じバージョンが
  既にキャッシュにあればダウンロードせずに再利用し、ダウンロードした
  バイナリは `--version` で照合してから使う。ダウンロードに失敗した
  場合は警告ログを出して、合わなくても最初の候補を最後の手段として使う
  (その場合はセッション作成時に chromedriver 自身のバージョンエラーが
  出る)。ブラウザのバージョンが取れない場合は照合せず最初の候補を
  そのまま使う (従来の動作)。`--diagnostics` は純粋な探索結果だけを
  出し、ダウンロードはしない。
  Chromium 用には snap のスタブ
  (`/usr/bin/chromedriver`、snap の chromedriver を呼ぶ) が正しい
  ドライバなので、こちらを優先して使う。snap の chromedriver
  (`/snap/bin/chromium.chromedriver`、Chromium snap 159.0.8154.58) は
  Google Chrome 用には使えない。メジャーバージョンは Chrome
  (159.0.8154.107) と一致するが、snap のサンドボックス内からは実 Chrome
  が見えず、セッション作成が `no chrome binary at
  /opt/google/chrome/chrome` で失敗する (2026-12-19 に実測)。
  Chromium snap 自体との組み合わせは、素の curl 経由の headless テスト
  では `Chrome instance exited` で起動しなかった (直接
  `chromium --headless --dump-dom` は動作するためテスト方法の問題の
  可能性が高く、原因は未特定)。アプリはプロファイルを
  `~/snap/chromium/common/tvjp-chrome` に置くため従来通り動作する
  (2026-12-18 に確認済み)。deb の Depends は
  `google-chrome-stable | chromium-browser` (どちらか一方) のため、
  Google Chrome を使う場合に chromium-browser を追加で入れる必要はない。
  deb パッケージと `make install` は chromedriver を同梱しない
  (2026-12-19 の方針変更。ブラウザのバージョンは環境で変わるため、
  同梱したドライバがユーザーの Chrome と合わないことがある)。
  インストール済みの Chrome に合うドライバは、初回利用時に Chrome for
  Testing から自動ダウンロードする（`~/.cache/selenium/...`。ネットワーク
  接続が必要）。ユーザーごとに自分のキャッシュへダウンロードされるため、
  別ユーザーでも Web チャンネルとチャンネル更新が使える。
  検索順の同梱パス (`<実行ファイルのディレクトリ>/../lib/tvjp/chromedriver`
  と `/usr/lib/tvjp/chromedriver`) は残す。旧 deb (0.2.0-2/0.2.0-3) を
  入れた環境に残っているドライバが合えばそのまま使え、合わなければ
  バージョン照合で使われずダウンロードフォールバックに進むため、
  残しておいても害がない。
  Chrome が apt で新しいメジャーに上がった場合も、ダウンロード
  フォールバックが合うドライバを自動で取ってくるため、deb の作り直しや
  手動での配置は不要である (ユーザー側の `~/.local/bin/chromedriver`
  が合えばそれが最優先で使われる)。
  なお thirtyfour 0.38 には WebDriver マネージャ (`WebDriver::managed` /
  `WebDriverManager`、`manager` feature、既定で有効) があり、対応する
  chromedriver の自動ダウンロード・起動・終了管理ができる。ただし tvjp
  では使っていない。理由は (a) ダウンロードだけを行う公開 API がなく
  `launch()` はダウンロード・起動・セッションを一体で行うため、tvjp
  のプロセスグループ単位の起動・終了管理 (孤児 chromedriver/Chrome の
  始末) と両立しない、(b) キャッシュ配置が Selenium Manager ではなく
  `~/.cache/thirtyfour/drivers/...` である、の 2 点。tvjp の
  ダウンロードは ureq + zip クレートで自前実装している (zip の
  ダウンロード時は ureq の既定のボディ上限 10MB を 64MB に上げる。
  chromedriver の zip は約 15MB)。
  (入手例: `curl -sL -o /tmp/cd.zip
  https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.59/linux64/chromedriver-linux64.zip
  && unzip -o -q /tmp/cd.zip -d /tmp && cp /tmp/chromedriver-linux64/chromedriver ~/.local/bin/`)
- **ブラウザ本体の探索順は `TVJP_CHROME` (旧 `TV_VIEWER_CHROME` も読む) → `/opt/google/chrome/chrome` → `chromium-browser` (PATH) → `/snap/bin/chromium`**。
  実 Chrome は google-chrome-stable パッケージのもので、場所は
  `dpkg -L google-chrome-stable` で確認できる
  (パッケージの実ファイルはすべて `/opt/google/chrome/` 配下。
  `/usr/bin/google-chrome` は /etc/alternatives 経由のシンボリックリンク)。
  Google Chrome が見つからない場合は chromium-browser (Chromium) を
  フォールバックとして使う。Chromium には Widevine CDM がないため
  DRM コンテンツ (TVer / ABEMA / NHK ONE) は再生できない
  (ステータス行にその旨を表示する)。Chromium のプロファイルは
  `~/snap/chromium/common/tvjp-chrome` (snap からは実 `~/.cache`
  に書けないため。`~/.cache/tvjp/chrome` を指定するとセッション
  作成が HTTP 500 で失敗する。2026-12-18 に確認)。
- **DRM (Widevine) は CEF では使えないが、実 Chrome では再生できる**。
  CEF 158 は `widevine-cdm-path` スイッチを処理せず (文字列が
  libcef.so に無い)、cef-rs に CDM 登録 API も無い。プロファイル下に
  CDM コンポーネントを手で置いても、起動時にコンポーネントアップデータ
  が削除する。実 Chrome では同じ CDM ファイルで EME が解決することを
  確認済みなので、問題は CEF 側の登録経路の欠如。TVer / ABEMA /
  NHK ONE の DRM 保護ストリームは CEF では再生できないため、この3
  サービスは selenium-chrome バックエンド (実 Chrome) で見る
  (`requestMediaKeySystemAccess('com.widevine.alpha')` は CEF では
  NotSupportedError)。
- **この CEF ビルドには H.264/AAC が無い** (プロプライエタリコーデック
  なし。`canPlayType` で H.264 は空、MSE H.264 は false。VP9/VP8/AV1 は
  可)。YouTube は VP9/AV1 で再生できるが、H.264 限定の配信
  (Twitch など) は再生できない (Twitch はエラー #4000)。
  H.264 付き CEF を自分でビルドすれば直る見込みだが未実施。
  Twitch は selenium-chrome バックエンド (実 Chrome) で見る。Servo バックエンドは実装済みだが非採用 (上記)。
- ログインが必要な機能 (コメント投稿など) は、ブラウザの中でそのまま
  ログインする。Cookie は CEF では `~/.cache/tvjp/cef`、実 Chrome
  では `~/.cache/tvjp/chrome` に保存される。
- ワンセグに切り替えると Web ページは `about:blank` に戻り、Web の音声は止まる。
  Web チャンネル (実 Chrome) から離れると、Chrome のウィンドウは閉じる。

## 全画面表示 (F11キー)

F11キーでアプリ全体を全画面にできる (2026-12-24、項目6)。winit の
全画面化 (`ViewportCommand::Fullscreen`) と同時に、チャンネル一覧
(上部パネル) とステータスバー (下部パネル) を隠すため、映像だけが
ウィンドウいっぱいに表示される。もう一度F11で元に戻る。ワンセグ・
Web チャンネル・チャンネル未選択のいずれでも使える。ステータスバー
の ⛶ ボタンでも同じ切り替えができる (2026-12-24、バッチ3。上部パネル
の「全画面 (F11)」ボタンは ⛶ への一本化のため除去した。ステータスバー
の「F11: 全画面」の直書き表示もやめ、⛶ ボタンのツールチップ
「全画面 (F11)」に移した)。パネルが隠れる全画面中は F11 でのみ
終了できる。全画面に入った直後は左上に「全画面表示中 — F11で終了」
の表示が約3秒出て、その後は映像だけになる。

既存の全画面との関係 (3 系統あり、別物):

- プレイヤーの全画面 (drive_player 経由、ウィンドウ内): Web チャンネル
  ではチャンネル切替時に自動でプレイヤーの全画面化ボタン (または CSS
  コンテナ拡大) により動画がタイルいっぱいになる。これは Chrome
  ウィンドウの中だけの話で、アプリのウィンドウは通常のまま。
- Chrome の全画面 (Embedded Wayland Server の toplevel): Chrome 自身
  が F11 で toplevel を全画面化するもの。埋め込みサーバが toplevel を
  最初から全画面状態で configure しており、F11 での出入りが可能
  (プローブ `probe_chrome_f11_toggle` で確認済み)。
- アプリの全画面 (今回の F11): winit 経由で tvjp 自身のウィンドウを
  全画面化するもの。

衝突の回避: アプリの F11 を優先する。F11 のキーイベントはアプリの
`logic()` で拾って全画面を切り替え、Web タイルから Chrome への転送
(`forward_web_input_wayland`) では F11 を送らない
(`key_forwarded_to_chrome`、単体テスト付き)。転送すれば Chrome の
toplevel 全画面も同時に切り替わり、2 系統が食い違うため。CEF 経路
はもともと F11 を転送しない (`key_vk` に F11 の対応が無い)。
埋め込みサーバのプローブはサーバへ直接 F11 を送るため影響を受けない。
全画面中もマウス・キーボードはそのまま使える (Web タイルへの入力転送
は全画面中も継続し、タイルが広がった分だけ `follow_chrome` が
Chrome のサーフェスを大きくする)。X11 フォールバックでも同じ
`ViewportCommand::Fullscreen` が使われる。Python API に全画面は無い
(ヘッドレスでは表示が無いため無意味。項目1の記録と同じ判断)。

## サイト運営者の皆様へのお願い (Chromium / Chrome on Linux 対応について)

tvjp は、Chromium (CEF) と実 Google Chrome (Selenium 経由)
を使って正規の Web サイトを視聴するためのアプリです。視聴自体は正規
の配信をそのまま見るもので、ダウンロードや録画、広告の除去などは行い
ません。

それにもかかわらず、Linux 上の Chromium や Chrome では「このブラウザ
では再生できません」と表示されたり、再生が始まらなかったりするサイト
があります。このため tvjp には、サイトごとに User-Agent を変える
苦肉の策 (`channels.toml` の `user_agent`) を入れていますが、これは
Chromium (CEF) だけでなく実 Chrome (Selenium 経由) でも行われており、
DRM やコーデックの問題を解決するものではなく、モバイルの UA ではサイト
がモバイル版レイアウトを返すなど副作用もあります。何より、視聴者が自分
の環境を偽らなければ見られない状態は、運営者の皆様にとっても本意では
ないはずです。

つきましては、Linux 上の Chromium / Chrome からの正規の視聴に対応して
いただけますよう、お願い申し上げます。対応していただければ、この偽装の
仕組みは不要になります。

なお、このプロジェクトは、著作権法第20条第2項第3号の規定について、
次のように理解しています (法的助言ではありません)。

> 著作権法第20条第1項は、「著作者は、その著作物及びその題号の同一性を
> 保持する権利を有し、その意に反してこれらの変更、切除その他の改変を
> 受けないものとする」と定めています。
>
> 一方、同条第2項は、「前項の規定は、次の各号のいずれかに該当する改変
> については、適用しない」とし、第3号は次の改変を挙げています。
>
> 「特定の電子計算機においては実行し得ないプログラムの著作物を当該
> 電子計算機において実行し得るようにするため、又はプログラムの著作物
> を電子計算機においてより効果的に実行し得るようにするために必要な改変」
>
> (出典: 著作権法第20条第1項・第2項第3号。条文は e-Gov 法令検索で確認)

すなわち、特定の電子計算機 (ここでは Linux 機) でプログラムを実行
できるようにするための改変は、同一性保持権の及ばないものとして法律が
明示している、とこのプロジェクトは理解しています。この理解が正しいか
どうかは、最終的には権利者・運営者の皆様のご判断に委ねられます。本節の
記載は法的助言ではなく、このプロジェクトの立場の表明です。

## 構成

- `src/receiver.rs` — `Receiver` トレイト。`Rx1segReceiver` は
  gr-isdbt-jp の C++ スタンドアロン `rx1seg` を子プロセスで起動し、
  TS を FIFO 経由で渡す。TMCC ロックは子プロセスの stdout の
  `RX1SEG LOCKED` / `RX1SEG UNLOCKED` 行で検出する。
  `FileReceiver` はファイル再生用。
- `player/` (tv-player 0.1.0、cdylib `libtvjp_oneseg.so`) — FFmpeg (ffmpeg-next) で TS を分離・復号。映像 H.264 → RGB24、音声 AAC → f32 ステレオ 48kHz。arib クレートで SDT からサービス名を取得し、TS バイトを tee して arib パーサにも流す。C ABI (`tv_player_start` / `tv_player_stop` / `tv_player_stats` / `tv_save_png`、ABI バージョン 1) でメインバイナリとやり取りする。
- `src/player_lib.rs` — `libloading` (dlopen) で `libtvjp_oneseg.so` を読み込む。読み込みに失敗した場合はワンセグを無効化し、その旨を表示する。
- `src/player.rs` — 再生の型 (`StreamInfo` / `VideoFrame` / `AudioChunk` / `PlayerEvent` / `VideoScheduler`) と、`.so` への薄いラッパー (`Player`)。FFmpeg を直接リンクしない。
- `src/app.rs` — eframe UI: チャンネル一覧、映像、番組情報、ロック状態、再生/停止、音声モード、音量 (ステータスバーのスライダー + ミュート)、Web チャンネル。
- `src/web.rs` — CEF (Chromium Embedded Framework) の Web ブラウザ。
  オフスクリーン描画で BGRA フレームを受け取り、音声は PCM で cpal へ。
  入力転送 (マウス/キーボード)、Widevine CDM の読み込み、サイトごとの
  User-Agent 偽装 (リクエスト単位のヘッダ上書き) もここで行う。
- `src/chrome.rs` — 実 Google Chrome (Selenium/chromedriver) の
  バックエンド。chromedriver を子プロセスで起動し、thirtyfour クレートで
  駆動する。メイン `<video>` の音量/ミュート (`set_video_volume` /
  `set_video_volume_async`) もここにある。専用スレッドが tokio ランタイムと WebDriver セッションを持ち、
  GUI とは mpsc チャンネルでやり取りする (ナビゲーションは非同期、JS
  実行は応答付き)。全 Web チャンネル用。
- `src/audio.rs` — cpal 音声出力 (失敗時は映像のみで続行)。音声モード
  (主音声/副音声/ステレオ) のチャンネル振り分けと、音量ゲイン
  (`VolumeGain`、cpal コールバック内でサンプルに掛ける) もここで行う。
- `scripts/rx1seg_live.py` — 旧ライブ用フローグラフ (Python)。現在は既定の
  受信経路としては使われず、リポジトリに残してあるだけ。現行の受信は
  `rx1seg` (gr-isdbt-jp) による。

## A/V 同期

音声をマスタークロックとする PTS スケジューリングで映像と音声を合わせる。

- 音声マスタークロック: cpal のコールバックが実際に消費したサンプル数から
  音声クロックを作る (cpal 0.18.2 に公開のストリーム時刻 API はない)。
  無音 (アンダーラン) はクロックを進めない。
- 映像は PTS でスケジューリング: 音声クロックがフレームの PTS に達したら
  表示する。150ms 以上遅れたフレームは破棄し、早いフレームは待つ。
- 開始時: クロックの原点は最初の音声 PTS のまま。最初の映像フレーム到着時に
  キュー内の映像より前の音声を破棄してカウントし、クロックを早送りする。
  開始・切替時はクロックをリセットする。
- 音声クロックが止まった場合のフォールバック: 1 秒以上クロックが進まない
  ことを検出して壁時計ペースに切り替える。音声クロックが再開すれば
  そちらに戻る。これがないと、音声が出ない環境で映像が完全に止まってしまう。
- 固定オフセットの微調整: `--audio-delay-ms N` (または `channels.toml` の
  `audio_delay_ms`) で調整できる。既定は 0。正の値で映像を遅らせる。
- ファイル再生も PTS スケジューリングで実時間ペースになる。

## 既知の制限

- EPG の番組タイトルはまだ表示されない (サービス名は表示される)。
  EIT の running event が取れていない。
- チャンネル切替・起動直後は映像まで 10〜25 秒かかる。
- ffmpeg のストリーム判定はライブ入力では probesize/analyzeduration を
  小さくしている (既定の 5MB だとワンセグの速度では約 96 秒かかるため)。
- プローブがフレームレートも取り逃すと、状態行が `320x180 0.0fps` と
  表示されることがある (映像自体は 15fps で出る。表示のみの問題)。
  fps は開いた時点の `avg_frame_rate` を使っているため。直すなら
  復号フレームのタイムスタンプから実測する。
- Xvfb など描画が遅い環境では描画速度が律速になることがある
  (フレームは破棄されず、表示が遅れるだけ)。

## Wayland マルチディスプレイでの表示 (問題3の調査、2026-12-19)

- マルチディスプレイで透明になるという報告は推測 (「かもしれない？ (別の条件かも)」)。原因の特定が目的で、修正は必須ではない。結論: **原因は特定できず、再現もしなかった。コード上に透明になる設定はなく、ネストした Wayland コンポジタでの 2 出力テストでもウィンドウは両出力で不透明だった。コードの修正はなし。**
- 前提の確認: 実機のセッション (Wayland GNOME) のディスプレイは 2026-12-19 時点で **1 台のみ** (単一ディスプレイ、1920x1080@60、scale 1.0。org.gnome.Mutter.DisplayConfig.GetCurrentState で確認)。マルチディスプレイの条件自体が現在の実機には存在しない。別のマシンで見たのか、推測かは未確認。
- コード調査 (eframe 0.38.0 / egui 0.38.0 / winit 0.30.13):
  - src/main.rs の NativeOptions は ViewportBuilder::default().with_inner_size([960.0, 640.0]).with_title(...) のみで、with_transparent を指定していない (既定は不透明)。clear_color のオーバーライドも、set_visuals による半透明テーマも、副ビューポート (show_viewport) もない。CentralPanel がウィンドウ全体を不透明色で塗る。
  - eframe の App::clear_color の既定値は Color32::from_rgba_unmultiplied(12, 12, 12, 180) (alpha 180) だが、これは transparent(true) のときだけ意味がある。transparent が false の場合、egui-wgpu の Painter はサーフェスの alpha モードに CompositeAlphaMode::Auto (実質 Opaque) を選ぶため、クリア色の alpha はコンポジタに無視される。将来 transparent(true) を付ける場合はこの既定値がそのまま透けるので、そのときは clear_color を不透明にオーバーライドすること。
  - 既知の上流の問題として、eframe 0.38.0 / winit 0.30.13 には Wayland でルートウィンドウが隠れている (occluded) と子ビューポートが空のまま残る問題がある (emilk/egui #9296) が、tvjp は副ビューポートを使わないため無関係。マルチディスプレイでウィンドウが透明になるという既知の問題は見つからなかった。
- 検証 (weston 14.0.2、X11 バックエンド、Xvfb :100 2560x900、2 出力: X11-1 1280x800 scale 1、X11-2 1024x768 scale 2、背景を純緑 0x00ff00 にして透過を目視可能にした):
  - 出力 2 (scale 2) で起動: ウィンドウは 1920 物理 px 幅で不透明に描画。ウィンドウ矩形内の緑ピクセルは ●ロック表示 (egui の Color32::GREEN = (0,255,0)) のみ。
  - 出力 1 (scale 1) で起動: ウィンドウは 962 px 幅 (960 + 枠) で不透明に描画。同様に緑は ● のみ。
  - 出力 2 → 出力 1 へのドラッグ移動後も不透明 (ウィンドウ下の影の部分に背景緑が暗くなって見えるのはコンポジタの影で、ウィンドウの透過ではない)。
  - 制限: weston の X11 バックエンドでは 2 つの出力ウィンドウが (0,0) で重なり、ドラッグ中のポインタが出力境界 (x=1279) で止まるため、出力 1 → 出力 2 へのライブ移動のスクリーンショット確認はできていない (逆方向は確認済み)。Mutter 実機でのマルチディスプレイ確認も未実施 (実機が単一ディスプレイのため)。
- 残る疑問点: 透明に見えたのはどの環境か (実機は単一ディスプレイのため、別のマシンか、Chrome ウィンドウ側か、あるいはウィンドウが描画されない瞬間を「透明」と見たか)。再現条件が分かれば改めて調査する。

## gr-isdbt 統合 (2026-12-15 に C++ スタンドアロンへ切り替え済み)

受信は gr-isdbt-jp (日本のテレビ向け派生版) の C++ スタンドアロン
`rx1seg` を子プロセスで起動する形になった (Python フローグラフからの
切り替え)。`rx1seg` は gr-isdbt-jp 1.1 の .deb で `/usr/bin/rx1seg`
に入る。残る選択肢:

- Rust が rtlsdr-nusb 等でドングルを直接開き、IQ をフローグラフの
  file source にパイプする (受信制御を Rust 側に寄せる)。
- 長期的には ISDB-T 復調そのものを Rust で実装する (現状、使える
  Rust クレートは存在しない)。

## デバッグの仕組み (Xvfb ハーネスと診断機能)

GUI のデバッグは、リポジトリ内の外部ハーネス `scripts/gui-debug.sh`
(Xvfb + xfwm4 + maim + xdotool) と、本体の小さな診断機能
(`tvjp --diagnostics` と `TVJP_DEBUG_STATE` のライブ状態ファイル)
のハイブリッドで行う。Xvfb の起動・スクリーンショット・クリックは
アプリ本体にはできない (外部にしか置けない) ためハーネス側に置き、
本体には内部状態の報告だけを持たせる。デバッグ用コードはフラグ・
環境変数で明示的に有効化したときだけ動き、通常実行時の挙動は変えない。

### ハーネス scripts/gui-debug.sh

bash 製。状態は `/tmp/tvjp-gui-debug/` に置く (state ファイル、
shots/、logs/、dumps/)。コマンド:

- `start [--display :98]`: 空きディスプレイで Xvfb + xfwm4 を起動し、
  DISPLAY と各 PID を state ファイルに書く。既に起動している場合は
  再利用する (同じディスプレイで二重起動しない)。
- `run [tvjp の引数...]`: 正しい環境変数 (DISPLAY、
  `TVJP_CHROMEDRIVER=$HOME/.local/bin/chromedriver`、`RUST_LOG=info`、
  `TVJP_DEBUG_STATE=1`) で tvjp をデタッチ起動 (setsid + nohup、
  出力は logs/ へ)。ウィンドウが出るまで最大 30 秒待ち、出たら
  `calibrate` (オフセット測定) を行う。
- `shot <名前>`: maim でフルスクリーン撮影し shots/<名前>.png に保存。
- `click <x> <y> [--root|--window]`: `--root` (既定) はスクリーン
  ショット座標そのまま (ルート座標)。`--window` はクライアント領域
  相対座標で、測定したフレームオフセットを自動で加算する。
- `status`: プロセス一覧 (state の PID + `pgrep -x` の件数)、/tmp 使用率、
  測定したオフセット値、デバッグ状態ファイルの要約、Wayland 要約
  (`chrome.embedded_wayland` + `web_tile` のフレームシリアル)、tvjp ログの末尾。
- `wayland`: Wayland セッションと内蔵サーバの状態表示 (外側の
  WAYLAND_DISPLAY / XDG_SESSION_TYPE / XDG_RUNTIME_DIR、ランタイム
  ディレクトリ内の `tvjp-wayland-*` ソケット一覧、
  `tvjp --wayland-status` の出力、デバッグ状態ファイルの要約)。
  Xvfb 下では Wayland セッションが無く embedded_wayland は無しになる
  (期待結果。X11 経路の確認)。Wayland 経路のライブ確認はネストした
  weston か実機デスクトップで行う。
- `stop`: state ファイルの PID 指定でのみ終了する (`pkill -f` は絶対に
  使わない。パターンが自分の SSH コマンド行にマッチしてセッションを
  殺すため)。tvjp は SIGTERM で正常終了させ (Drop が Chrome を殺す)、
  Xvfb / xfwm4 も自分の起動したものだけを終了する。残存プロセスは
  一覧するだけで殺さない。
- `calibrate [--verify]`: フレームオフセットの測定 (下記)。`--verify`
  はスポーツジャンルのラジオボタンをクリックし、デバッグ状態ファイルの
  `genre_filter` がスポーツになることを確認してから総合に戻す。
- `dump [名前]`: スクリーンショット + tvjp ログ末尾 + プロセス一覧 +
  /tmp 使用率 + `tvjp --diagnostics` 出力 + `tvjp --wayland-status`
  出力 + デバッグ状態ファイルを
  タイムスタンプ付きディレクトリ (dumps/<日時>[-名前]/) にまとめる。
  失敗時の自動収集用。

### 座標モデルとフレームオフセットの動的測定 (2026-12-19 調査)

Xvfb 下で「クリックが約 22px 下にずれる」とされていた件の調査結果
(2026-12-19、Xvfb :98/:99、xfwm4、ウィンドウ 960x640):

- `xdotool mousemove` / `click` の座標はルート座標そのもの
  (`getmouselocation` で確認済み)。maim のフルスクリーン撮影も
  ルート座標。maim が描くカーソルの先端も真のポインタ位置と一致する
  (先端のずれは 1〜4px)。つまりルート座標のクリックにオフセットは
  不要で、約 22px のずれは描画の問題ではない。
- 原因は `xdotool getwindowgeometry` の位置が、真の位置にフレーム
  分 (左ボーダー + タイトルバー) を加えた値になること (二重計算)。
  測定値: クライアント真位置 (5,29) に対し xdotool は (10,58) を返す。
  ウィンドウを移動しても差は常にフレーム分 (5,29) のまま。
  ウィンドウ位置を xdotool の値から計算してクリックすると、その分
  だけ下 (と右) にずれる。これが約 22px (タイトルバー高さの目測) の
  正体。
- 対処は動的測定のみで、値はハードコードしない。`calibrate` は
  `_NET_FRAME_EXTENTS` (xprop、左・右・上・下 = 5, 5, 29, 5) を
  主手段とし、取得できない場合は xdotool 位置 − xwininfo 位置の差
  (二重計算の差分がそのままフレーム分になる) をフォールバックとし、
  それも駄目なら 0,0 とする。測定値は state ファイルに保存し、ログに
  出す。環境変数 `TVJP_GUI_OFFSET="X,Y"` (または `TVJP_GUI_Y_OFFSET`)
  が設定されている場合は測定値より優先する。
- 注意: ウィンドウ出現直後は WM が `_NET_FRAME_EXTENTS` をまだ設定
  していないことがある (xprop は `<atom>:  not found.` を返す)。
  測定は最大 5 秒リトライし、数値 4 つでなければ未測定として扱う。
  取得した CLIENT_X/Y (xwininfo の絶対位置) も同様にリトライする。
  また `click --window` は `CLIENT_X/Y + 指定座標` をルート座標に
  変換する。ウィンドウ相対とルート座標を混同しないこと。

### tvjp --diagnostics

`tvjp --diagnostics` は、解決された環境を JSON で標準出力に出して
終了する。GUI もチューナーも触らず、何も書き込まない。出力例:

```json
{
  "tool": "tvjp",
  "build": {"version": "0.7.0", "git_commit": "ceaeb1a",
            "features": {"cef": false, "servo": false}},
  "paths": {
    "chrome": "/opt/google/chrome/chrome",
    "chrome_kind": "chrome", "chrome_version": "159.0.8154.107",
    "chromedriver": "/home/<user>/.local/bin/chromedriver",
    "player_lib": "/home/<user>/.local/lib/tvjp/libtvjp_oneseg.so",
    "player_lib_error": null,
    "chrome_profile": "/home/<user>/.cache/tv-viewer/chrome",
    "rx1seg": "/usr/bin/rx1seg",
    "channels_toml": "/home/<user>/.local/bin/channels.toml",
    "cache_dir": "/home/<user>/.cache/tvjp", "debug_state": null
  },
  "backends": {"selenium_chrome": true, "ffmpeg_player_lib": true,
               "rx1seg": true, "cef": false, "servo": false,
               "wayland": true, "embedded_wayland": false},
  "wayland": {"feature": true, "wayland_display": null,
              "xdg_session_type": null, "xdg_runtime_dir": "/run/user/1000",
              "runtime_dir": "/run/user/1000",
              "embedded_server_would_run": false,
              "note": "diagnostics never starts the embedded server; live state: tvjp --wayland-status (GUI with TVJP_DEBUG_STATE=1)"},
  "channels": {"found": true, "total_1seg": 9, "total_web": 143,
               "by_genre_1seg": {"総合": 9}, "by_genre_web": {"スポーツ": 14},
               "settings": {"hwaccel": "none", "audio_mode": "stereo",
                            "audio_delay_ms": null,
                            "freq_correction_ppm": -75.0,
                            "guard_interval": 0.125}},
  "environment": {"display": ":98", "tvjp_chrome_set": false,
                  "tvjp_chromedriver_set": false,
                  "tvjp_player_lib_set": false, "isdbt_rx1seg_set": false}
}
```

`git_commit` は build.rs がビルド時に `git rev-parse --short HEAD`
で埋め込む (git がない環境では "unknown")。`chrome_profile` は
旧 tv-viewer パスへのフォールバックを含む実際の解決結果。
`--channels <パス>` で channels.toml の場所を指定できる (存在しない
パスは無視され、通常の探索順にフォールバックする)。
`wayland` セクションは 2026-12-19 の追加 (項目1)。`feature` は
`wayland` feature のコンパイル有無、`wayland_display` /
`xdg_session_type` / `xdg_runtime_dir` はそのままの環境変数
(未設定は null)、`runtime_dir` は内蔵サーバのソケットが置かれる
ディレクトリ (`EmbeddedServer::runtime_dir()`。feature なしでは
null)、`embedded_server_would_run` は `WAYLAND_DISPLAY` の有無と
feature から決まる起動判定 (`chrome::use_embedded_wayland()`)。
`--diagnostics` はサーバを起動しないため、ライブ状態は含まない
(ライブ状態は下の `--wayland-status`)。`backends` の
`embedded_wayland` (同じ起動判定) と `build.features.wayland` は
従来通り。実装は `src/diagnostics.rs`。テストは同ファイル内
(`report_has_required_keys` ほか、`wayland_section_is_present_and_additive`)。

### tvjp --wayland-status

`tvjp --wayland-status` は、静的な `wayland` セクション (上記と
同じ) に、実行中の GUI のデバッグ状態ファイルから読んだライブ状態
(`live`) を付けた JSON を標準出力に出して終了する。GUI もサーバも
起動せず、何も書き込まない。終了コードは常に 0 で、ライブ状態の
有無は JSON で分かる。出力例 (GUI が動いていない場合):

```json
{
  "tool": "tvjp",
  "wayland": {"feature": true, "wayland_display": null,
              "xdg_session_type": null,
              "xdg_runtime_dir": "/run/user/1000",
              "runtime_dir": "/run/user/1000",
              "embedded_server_would_run": false,
              "note": "diagnostics never starts the embedded server; live state: tvjp --wayland-status (GUI with TVJP_DEBUG_STATE=1)"},
  "live": {"debug_state_file": "/home/<user>/.cache/tvjp/debug-state.json",
           "found": false, "gui_running": false,
           "embedded_wayland": null, "web_tile": null,
           "reason": "no debug-state file; run the GUI with TVJP_DEBUG_STATE=1"}
}
```

`live` の読み方: `debug_state_file` は読んだファイル
(`TVJP_DEBUG_STATE` がパス指定ならそれ、未設定なら既定パス。
GUI 側の環境変数を見るのではなく、このコマンドの環境で決まる)。
`found` はファイルの有無、`gui_running` はファイル内の `pid` が
生きているか (`/proc/<pid>` の有無。ファイルが残ったまま GUI が
死んだ stale な場合に false になる)。`embedded_wayland` は
ファイルの `chrome.embedded_wayland` そのもの (ソケット名・
ソケットパス・クライアント数・toplevel マップ有無・各サイズ・
フレームシリアル・最終ポインタ)、`web_tile` はタイルのサイズと
フレームシリアル (フレームが流れているかの確認用)。
`embedded_wayland` が無い場合は `reason` が付く (X11 セッションか
feature なしでサーバが無い場合)。実装は `src/diagnostics.rs`
(`wayland_status_json` / `run_wayland_status`)。テストは同ファイル内
(`wayland_status_reports_missing_state_file`、
`wayland_status_reads_embedded_server_from_state_file`)。

### ライブ状態ファイル TVJP_DEBUG_STATE

`TVJP_DEBUG_STATE` を設定すると、GUI が現在の状態を JSON ファイルに
約 2 秒ごとに書き出す (logic() の末尾から呼ぶ。未設定時は従来通り
何も書き出さない)。値はパス、または "1"/"true" で既定
(`~/.cache/tvjp/debug-state.json`)。空・"0"・"false" は無効。
書き込みは一時ファイル + リネームで原子的に行い、失敗しても通常動作
には影響しない (debug ログ 1 行で次の周期に再試行する)。

含まれるもの: タイムスタンプ、PID、uptime、バージョン、git_commit、
playing、status、genre_filter、audio_mode、hwaccel、選択中の 1seg /
Web チャンネル (id・name)、locked (受信ロック)、video (幅・高さ・
ストリーム fps・デコーダ)、service (id・name・番組タイトル)、frames
(表示・破棄)、fps (表示フレーム数から実測)、audio (レート・
チャンネル数)、chrome (active・running・current_url・last_error・
window、Wayland 時は `embedded_wayland`: ソケット名・ソケットパス・
接続クライアント数・toplevel マップ有無・target / configured /
frame サイズ・フレームシリアル・最終ポインタ)、backends (cef・chrome・servo・player_lib・rx1seg)、
config_path。ハーネスはこのファイルを `status` / `calibrate --verify`
/ `wayland` で読み、スクリーンショットなしで状態を確認する。

## 共有ライブラリ libtvjp と Python API (項目3、2026-12-19 指示・2026-12-24 実装)

### 構成

- `src/lib.rs` — ライブラリクレートの起点。旧 `src/main.rs` の全内容
  (モジュール宣言、CLI、GUI 起動、ヘッドレスモード) をそのまま移し、
  `main()` を公開関数 `run()` にしたもの。モジュールはすべて
  `pub mod` なので、Rust からもライブラリとして使える。
- `src/main.rs` — 薄いラッパー。`fn main() { tvjp::run() }` のみ。
- `src/ffi.rs` — 共有ライブラリの C ABI (`tvjp_*` 関数群)。
  `src/lib.rs` から `pub mod ffi` として公開される。
- `python/src/tvjp/__init__.py` — ctypes ラッパー (純 Python)。
  `python/check_api.py` — 検証スクリプト (後述)。
- `Cargo.toml` の `[lib]`: `crate-type = ["rlib", "cdylib"]`。
  1 回のビルドで `libtvjp.rlib` (バイナリ用) と `libtvjp.so`
  (Python 用) の両方ができる。`tv-player` (`player/`、
  `libtvjp_oneseg.so`、1seg 復号専用) とは別物で、共存する。

### 提供形態の選択: (a) rlib + cdylib (採用) vs (b) バイナリの動的リンク

(a) を採用した。バイナリは rlib を静的にリンクして自己完結を維持し、
`.so` は Python 用にだけ提供する。理由:

- CLI の配布・インストールの堅牢さ: (b) ではバイナリが
  `libtvjp.so` を実行時に見つける必要があり、rpath や
  `LD_LIBRARY_PATH`、deb の配置の設計が必要になる。見つからなければ
  CLI そのものが起動しない。既存の利用者 (deb / `make install` /
  リポジトリからの直接実行) の起動経路を一切変えない (a) の方が、
  壊れる場所が少ない。
- 既存の分離パターンとの整合性: `libtvjp_oneseg.so` も、メインバイナリ
  が dlopen で必要時にだけ読む「任意の部品」である。`libtvjp.so` も
  同じ位置づけ (Python を使う人だけが必要) で、バイナリの起動には
  不要。`ldd target/release/tvjp` に `libtvjp.so` も `libav*` も
  出ないことを確認した。
- 欠点: `.so` とバイナリに同じコードが二重に入る (libtvjp.so 約
  14MB)。ディスク容量とのトレードオフだが、CLI の起動の確実さを
  優先した。Python を使わない利用者には `.so` は不要で、
  `make install` / deb には同梱される (削除しても CLI は動く)。

インストール先は `libtvjp_oneseg.so` と同じ `$(PREFIX)/lib/tvjp/`
(`make install`、`deb` とも)。Python ラッパーはこのパスを
  探す (後述の探索順)。バイナリは `.so` を探さない。

### バインディング手法の選択: C ABI + ctypes (採用) vs PyO3 / maturin

C ABI + ctypes を採用した。理由:

- ビルド依存関係: PyO3 は Rust 側の依存追加 + maturin が要る。
  C ABI なら Python 開発ヘッダも maturin も不要で、
  `cargo build --workspace --release` だけで `.so` ができる。
- Python バージョン間の互換性: C ABI は CPython のバージョンに
  依存しない (この環境は Python 3.14)。PyO3 の abi3 でも近いことは
  できるが、ctypes ならそれすら不要。
- 項目4 (pip wheel) のしやすさ: wheel は `.so` + 純 Python の
  ラッパーだけを運べばよく、インストール時に何もコンパイルしない。
  PyO3 + maturin だと wheel のビルド設定が別途要る。
- 欠点: 文字列の所有権を手で管理する (`tvjp_free_string` で解放)。
  JSON 境界にしているため、呼び出し側は「JSON 文字列を受け取り、
  パースして解放する」だけの単純な規約で済む。FFI 層のテスト
  (`src/ffi.rs` の `#[cfg(test)]`) で JSON 性・NULL 安全性を
  検査している。

### C ABI (`src/ffi.rs`)

命名は `tvjp_*`。文字列を返す関数はヒープ確保した UTF-8 JSON
文字列を返し、呼び出し側が `tvjp_free_string` で解放する。
失敗は `{"ok": false, "error": "..."}` の JSON (NULL を返すのは
`tvjp_play_start` のみで、理由は `tvjp_last_error` で取る)。
パニックは FFI 境界で捕捉し、エラー JSON / NULL に変える
(ホストプロセスを巻き込まない)。

- `tvjp_free_string(s)` — 返された文字列を解放する。NULL 可。
- `tvjp_last_error()` — `tvjp_play_start` の失敗理由を JSON で返す。
- `tvjp_version()` — バージョン・git コミット・feature
  (`wayland` / `cef` / `servo`)。
- `tvjp_channels(channels_path)` — チャンネル一覧。`channels_path`
  は NULL で通常の探索。1seg (`id` / `name` / `freq_mhz` /
  `genre`) と Web (`id` / `name` / `url` / `backend` / `genre`)、
  件数、読んだパスを返す。
- `tvjp_diagnostics(channels_path)` — `tvjp --diagnostics` と同じ
  レポート。
- `tvjp_wayland_status()` — `tvjp --wayland-status` と同じレポート。
  GUI もサーバも起動しない。
- `tvjp_chrome_available()` — selenium-chrome バックエンドが
  今使えるか (bool)。
- `tvjp_chromedriver()` — 使う chromedriver のパス (必要なら
  ダウンロードする)。
- `tvjp_refresh(channels_path)` — チャンネル更新 (GUI の
  「チャンネル更新」ボタンと同じ)。ヘッドレス Chrome + ネットワーク
  を使い、数十秒かかる。`{"ok": true, "summary": "..."}` を返す。
- `tvjp_play_start(channel_id, channels_path)` — Web チャンネルの
  ヘッドレス再生を開始し、不透明なセッションハンドルを返す。
  ヘッドレス Chrome (セッションごとの使い捨てプロファイルのため
  GUI のプロファイルや再生中の GUI 再生に触れない) で開き、
  GUI と同じ `navigate_with_click` (自動再生 + プレイヤー駆動) で
  再生する。1seg の id と selenium-chrome 以外の backend は
  エラーになる (1seg 再生は GUI の受信 + 復号が必要なため)。
- `tvjp_play_state(session)` — 再生状態 (`running` /
  `current_url` / `last_error` / `drive_gen`)。
- `tvjp_play_eval(session, script)` — ページで JS を実行して値を
  返す。WebDriver の `execute` のため、値を返すにはスクリプトに
  `return` が要る (例: `return document.title`)。
  DRM テストと同じ `eval`。30 秒でタイムアウトする。
- `tvjp_play_stop(session)` — Chrome + chromedriver を終了し、
  使い捨てプロファイルを削除してハンドルを解放する。NULL 可。

セッションのハンドルは `Arc<TvjpSession>` への生ポインタ
(グローバルレジストリなし)。各 FFI 呼び出しは一時的に Arc を
再構成して clone を保持するため、複数スレッドからの同時呼び出しは
安全で、実行中の呼び出しがある間の `tvjp_play_stop` はセッションを
解放しない。`stop` は冪等に close する (backend の take)。
ただし `stop` 自体はハンドルあたり最大1回: 返った後のハンドルの
再利用は未定義動作 (free 後の使用と同じ)。

### Python API (`python/src/tvjp/__init__.py`)

`Tvjp` クラス (ctypes ラッパー)。`libtvjp.so` の探索順:

1. 環境変数 `TVJP_LIB_PATH`、
2. インストール先 (`~/.local/lib/tvjp/`、`/usr/local/lib/tvjp/`、
   `/usr/lib/tvjp/`)、
3. チェックアウトの `target/release/libtvjp.so`、
4. `tvjp` バイナリの隣 / `../lib/tvjp/`、システムのライブラリパス。

使い方:

```python
from tvjp import Tvjp

tv = Tvjp()
print(tv.version())          # {"version": "0.7.3", ...}
ch = tv.channels()           # {"total_1seg": 9, "total_web": 141, ...}
print(tv.diagnostics())      # --diagnostics と同じ内容
print(tv.refresh())          # チャンネル更新 (遅い)
with tv.play("abema-news") as s:
    print(s.state())         # {"running": True, "current_url": ..., ...}
    print(s.eval("return document.title"))
```

`Session` はコンテキストマネージャ (`with` を抜けると停止)。
`TvjpError` はライブラリ側のエラーをそのまま伝える。

検証スクリプト (`python/check_api.py`): バージョン、チャンネル一覧
(1seg 9 件・Web 141 件・`nhkone` の存在)、診断情報、Wayland 状態、
chromedriver、未知 id / 1seg id の拒否を確認する。`--play <id>` を
付けるとヘッドレス再生まで確認する (URL への遷移と `<video>` の状態)。

### Python API の拡充 (項目1、2026-12-24)

項目3の 13 関数に 11 関数を追加した (計 24 関数)。流儀は項目3
と同じ: JSON 境界、パニックは FFI 境界で捕捉、失敗は
`{"ok": false, "error": "..."}`。

- `tvjp_genres()` — 既知のジャンル 11 件を GUI のラジオボタン順
  で返す (`config::GENRES`)。`{"ok": true, "genres": [...]}`。
- `tvjp_channel(channel_id, channels_path)` — 1 チャンネルを ID
  指定で取得する。`{"ok": true, "kind": "1seg" | "web",
  "channel": {...}}`。未知の id はエラー。
- `tvjp_config(channels_path)` — `channels.toml` の設定
  (`freq_correction_ppm` / `guard_interval` / `hwaccel` /
  `audio_delay_ms` / `audio_mode`) を読む。`tvjp_diagnostics` の
  `channels.settings` と同じ内容の軽量な読み取り。
- `tvjp_set_audio_mode(mode, channels_path)` — 1seg の音声モード
  (`stereo` / `main` / `sub`) を設定する。GUI の
  「音声: 主音声 / 副音声 / ステレオ」ボタンと同じ設定で、
  `Config::save_audio_mode` で `channels.toml` に書き戻す
  (コメントや他の行は保持)。`channels_path` を指定すればその
  ファイルに書き、NULL なら GUI と同じ書き込み先
  (`writable_config`: システム既定ならユーザーのコピーへ)
  を使う。未知のモードはエラー。
  `{"ok": true, "audio_mode": "main", "path": "..."}` を返す。
- `tvjp_chrome_version()` — selenium-chrome バックエンドが使う
  ブラウザ (`browser`: "Google Chrome" / "Chromium"、
  `version`、`path`、`widevine`: DRM 可否)。
- `tvjp_play_video(session)` — ページのメイン `<video>` の状態
  (`exists` / `paused` / `muted` / `volume` / `current_time` /
  `duration` / `ready_state` / `width` / `height`)。選択規則は
  プレイヤー駆動と同じ (100x100px 超で最大の video)。まだ
  video が無いときは `{"ok": true, "video": {"exists": false}}`
  (マウントされるまでポーリングする)。
- `tvjp_play_pause(session)` — メイン video を一時停止する
  (`v.pause()`)。実行後の video 状態を返す。
- `tvjp_play_resume(session)` — メイン video を再開する
  (`v.play()`)。`play()` は Promise のため `execute_async` で
  解決・拒否を待ってから状態を返す。`play()` を拒否する
  プレイヤー (TVer が `play()` を abort する) では返された状態
  が `"paused": true` のままになる — 呼び出し側は返値を
  確認すること (成功を仮定しない)。
- `tvjp_play_mute(session, muted)` — メイン video のミュート /
  ミュート解除 (`v.muted = ...`)。実行後の *実際の* `muted`
  を返す: プレイヤーが自分の muted 状態を再適用することが
  ある (Twitch について駆動側の注記がある) ため、呼び出し側は
  返値を確認すること。
- `tvjp_play_volume(session, volume)` — メイン video の音量
  (0.0–1.0、範囲外はクランプ、非有限値はエラー)。実行後の
  *実際の* `volume` を返す。
- `tvjp_play_click_video(session)` — 最初の `<video>` 要素を
  Selenium の element click でクリックする (DRM テストと同じ
  `ChromeBackend::click_video`、30 秒でタイムアウト)。
  `{"ok": true, "clicked": true | false}`。他の要素が動画の
  中心を覆っていると "element click intercepted" のエラーに
  なる (プレイヤー駆動の座標指定マウスクリック
  `drv_click_video_center` とは別物で、そちらは最前面の要素を
  クリックする)。ほとんどのプレイヤーでは動画のクリックが
  再生 / 一時停止のトグルになるため、再生状態が問題なら後で
  `tvjp_play_video` で確認すること。

Python 側は `Tvjp.genres()` / `channel(id)` / `config()` /
`set_audio_mode(mode)` / `chrome_version()` と、
`Session.video()` / `pause()` / `resume()` / `mute(muted=True)` /
`volume(level)` / `click_video()` を追加した。
`check_api.py` も拡張した (ジャンル、ID 指定取得、設定の読み取り、
一時ファイルでの音声モード往復、Chrome バージョン、
`--play` 時のセッション制御)。

追加しなかったもの (アプリに無いか、土台が無いため):

- 全画面の API: ヘッドレス再生では表示が無いため無意味
  (駆動の CSS 塗りつぶしは表示タイル用)。GUI の全画面は
  F11 によるアプリ全体の全画面 (「全画面表示 (F11キー)」の節を
  参照) で、ヘッドレスのセッションには表示が無いため API に
  していない。
- チャンネル更新の進捗・状態: `run_refresh` は同期関数で進捗の
  フックが無い。進捗を出すには refresh.rs の分割が必要で、
  今回は見送った (非同期 refresh は今後の課題)。
- 1seg の再生・受信状態: 1seg 再生は GUI の受信 + 復号が
  必要で、Python API からはできない (項目3と同じ制限)。
  1seg プレイヤー自体の有無は `tvjp_diagnostics` の
  `backends.ffmpeg_player_lib` / `rx1seg` で分かる。

### 次/前のチャンネル (n3、2026-12-24)

2026-12-24 ~16:22 JST の指示の項目3。次の・前のチャンネルへ
移動する API を追加した (FFI 2 関数、計 26 関数)。

**「次/前」の意味**: 現在のチャンネルのジャンルの一覧の中での
次/前。末尾で折り返す。一覧は GUI のチャンネル表示と同じ順序
(1seg を先に、次に Web、どちらも地域順:
国内・海外・アジア・韓国・中国・英語の順。同じ地域では
channels.toml の順)。再生中のチャンネルが無い場合は、選択中の
ジャンル (GUI) の先頭 (次) / 末尾 (前) が対象になる。

**共有ロジック** (`src/config.rs`): GUI とヘッドレスセッションが
同じ一覧を歩くよう、順序の計算を `Config` に置いた。

- `region_order(name)` — 地域順の優先度 (0 国内〜5 英語)。
  `src/app.rs` から移動した (テストも一緒に移動)。
- `GenreChannel` — ジャンル一覧の 1 項目 (1seg か Web)。
  `is_headless_playable()` は selenium-chrome の Web チャンネル
  のときだけ真 (1seg は GUI の受信 + 復号が必要で、CEF / Servo
  にはヘッドレスセッションが無い)。
- `Config::channels_in_genre(genre)` — 1 ジャンルの一覧を GUI
  の表示順で返す。
- `Config::neighbour_channel(current_id, forward)` — 指定 id の
  次 (`forward = true`) / 前 (`false`) のチャンネルを返す。
  末尾で折り返し、1 チャンネルだけのジャンルでは自分自身を返す。
  未知の id は `None`。

**アプリ側** (`src/app.rs`): `ViewerApp::play_next_channel()` /
`play_prev_channel()` を追加した (メディアキー ⏭ / ⏮ が
この名前で呼ぶ)。再生中のチャンネル
のジャンルで `neighbour_channel` を引き、1seg なら
`start_channel`、Web なら `start_web_channel` で切り替える
(既存の切替経路と同じで、1seg/Web 間の移動もそのまま動く)。
再生中でなければ選択中のジャンルの先頭 / 末尾へ行く。
メディアキーへの結び付けは「メディアキー (MPRIS)」の節の通り
済んでいる。次/前チャンネルの GUI ボタンはまだ無い (後の項目)。

**FFI** (`src/ffi.rs`):

- `tvjp_play_next(session)` / `tvjp_play_prev(session)` —
  セッションをそのジャンルの次の / 前の Web チャンネルへ移す。
  現在の Chrome を終了し、同じ使い捨てプロファイルで新しい
  ヘッドレス Chrome を起動する (セッションが覚えている
  channels.toml を読み直すため、更新後の編成にも追従する)。
  1seg や selenium-chrome 以外の項目は飛ばし、飛ばした id を
  `"skipped"` に入れる。`{"ok": true, "channel_id",
  "channel_name", "previous_channel_id", "skipped": [...]}` を
  返す。ジャンルに再生可能な Web チャンネルが他に無いときは
  自分自身へ戻る (飛ばした項目だけが `"skipped"` に入る)。
  NULL / 停止済みセッションはエラー JSON。新しい Chrome の
  起動に失敗したときはセッションは停止状態になる (古い Chrome
  は既に終了しているため、`tvjp_play_state` は closed を返す)。
- セッションが現在のチャンネルを覚えるため、`TvjpSession` に
  起動時の channels.toml パスと、(id, 名前) を `Mutex` で持たせた
  (`*const` ハンドル経由で切替時に更新する)。`tvjp_play_start`
  の Chrome 起動は `start_headless` に切り出し、切替と共有した。

Python 側は `Session.next()` / `prev()` を追加した (戻り値は
上記の dict)。`check_api.py` も拡張した (`--play` 時に next で
同じジャンルの Web チャンネルへ移り、state が一致することと、
prev で元のチャンネルに戻ることを確認する。隣の id はライブ
編成で変わるため固定値では assert しない)。

### 検証記録 (2026-12-24)

- `cargo build --workspace --release` 成功 (既定・wayland あり)。
  警告なし (ベースラインの既存 2 警告は、コードがライブラリの
  `pub fn` になったため出なくなった)。
  `cargo build --workspace --release --no-default-features` も成功。
- `cargo test --workspace --release`: tvjp 72 passed (FFI 7 件を
  含む。項目1時点は 65 件)、tv-player 2 passed、0 failed。
- 1seg 回帰: 録画 ch27 TS (`gr-isdbt-ch27-1seg-20261214.ts`) の
  ヘッドレス復号が 424 フレーム (packets=1108、audio 663、
  NHK携帯G・東京)。
- DRM 軽量化テスト: DRM 軽量化テスト: 失敗 — ただし項目3の回帰ではない。TVer の VOD エピソード (https://tver.jp/episodes/ep9niwjqiy) が 150 秒以内に再生開始しなかった (paused: true、currentTime が 0.13 で止まる)。EME (com.widevine.alpha) は解決した。 無変更の 92334c2 の別ワークツリーでも同じエピソード・同じ箇所で失敗したため (158.47 秒。項目3ビルドは 157.93 秒)、サイト側・時間帯の条件による既存の問題。 エピソードページには #episode-play の再生ボタンが動画を覆っており、click_video が intercept される。ABEMA / Twitch / NHK ONE までは到達しなかった (TVer が最初のチャンネル)。chrome.rs は今回変更していない。
- Xvfb 下の GUI テスト (X11 経路。`TVJP_BIN` で項目3ビルドを指定する こと。既定ではインストール済みの tvjp が起動する): ワンセグ ch27 ライブ再生 (ロック、14.9fps、スクリーンショットで映像を確認)。TVer 日テレ系は Chrome が タイルに表示され https://tver.jp/live/ntv に遷移したが、この時間帯はライブ番組が 無く静止画の案内表示のみ (2 枚のスクリーンショットの差分 0px)。ABEMA NEWS は タイルで再生中 (6 秒間隔の 2 枚で 325,314px が変化、スクリーンショットで映像を確認)。 NHK ONE はログイン壁の表示まで確認 (アカウント登録のお願いダイアログ)。
- Python API: `python3 python/check_api.py` が全チェック PASS
  (バージョン、チャンネル一覧、診断情報、Wayland 状態、
  chromedriver、未知 id / 1seg id の拒否)。
  `--play abema-news` ではヘッドレス Chrome で ABEMA NEWS に遷移
  し (`current_url` が `https://abema.tv/now-on-air/abema-news` に
  なり、`drive_gen` が 1)、`<video>` が再生中であることを確認した
  (`paused: false`、`readyState: 4`、`currentTime` が進む)。
  セッション終了後に使い捨てプロファイルが残らないことも確認した。
- CLI の動作は変更前と同一: `tvjp --diagnostics` の出力が
  ベースラインと同一項目を含み、バイナリは `libtvjp.so` /
  `libav*` をリンクしない。FFmpeg なしでも起動する性質は維持
  (1seg は `libtvjp_oneseg.so` 経由のまま)。

### DRM 軽量化テストの TVer 失敗の修正 (2026-12-24)

- 原因: TVer の VOD エピソードページは UA でプレイヤーが変わる。Windows UA (tver-fuji の `user_agent = "windows-chrome"`) ではメインの video.js プレイヤー (`vjs_video_3_html5_api`) + サムネイルオーバーレイの大きな再生ボタン `#episode-play` (`<button aria-label="再生">`、動画全体を覆う) が出る。Linux UA ではミュートのプレビュー再生 (`video-player_html5_api`、約33秒で停止) になるため、Linux UA での再現は別状態になる。
- `#episode-play` のクリックが再生開始の鍵で、順序が重要。`video.play()` (ミュート含む) を先に呼ぶと、play の promise は解決する (`play-called`) が動画は直後に再停止し (`currentTime` が 0.01〜0.04 ずつしか進まない)、しかも `#episode-play` が DOM から消える。以後はボタンを押せず、再生は永久に始まらない。これが DRM テストの失敗 (150 秒で `paused: true` のまま) の直接の原因。`click_video` (<video> 要素への WebDriver クリック) は `#episode-play` に intercept されて失敗する。
- `#episode-play` を実クリックすると、初回プロファイルでは年齢アンケートのモーダル (生年月日 `birthYear` / `birthMonth`、性別 `genderCode`、郵便番号 `postCode`、送信ボタン「回答する」) が開く。モーダルが開いた後ならミュート `play()` は通る (動画が再生開始する)。
- 修正 (`src/chrome.rs` のみ):
  - テスト側 `poll_main_video`: TVer ではまず `#episode-play` の出現を最大30秒待って実クリックする (新しい `ChromeCmd::ClickSelector` + `click_selector` + `click_css_element`)。その後にアンケートを回答し (`TVER_QUESTIONNAIRE_JS`。ABEMA のアンケート回答と同じ方式で、ダミーの成人プロフィール: 生年1990・生月4・性別は最初のラジオボタン・「回答する」をクリック)、ミュート `play()` をポーリングし続ける (3回までの上限を撤廃。150秒の予算が上限)。クリック前に `play()` を呼ばないことが要点。
  - 実使用側 `drive_player`: TVer の場合、再生ラウンド後の遅延モーダル処理で同じアンケートに回答する (`answer_tver_questionnaire`。ABEMA の `answer_abema_questionnaire` と同じ形)。モーダルが残るとミュート解除・全画面のボタンクリックが intercept されるため。再生自体はモーダルが開いたままでも始まるが、後段の操作のために閉じる。なお `drive_player` は元から再生ボタンの試行 (`button[aria-label="再生"]` = `#episode-play`) を `play()` より先に行うため、順序の罠にはまらない。
- 検証 (2026-12-24、エピソードはトップページ先頭の ep9niwjqiy。時刻は各ログに記録):
  - DRM 軽量化テスト (代表5ch): Wayland 側 (ネストした weston、Embedded Wayland Server 経路) で PASS (132.65 秒)。TVer / ABEMA NEWS / Twitch が `playing: true`、NHK ONE G/E は EME 解決 (ログイン壁のため再生は assert せず)。X11 フォールバック (一時的な Xvfb) でも PASS (120.06 秒)。修正前の同テストは Xvfb で `playing: false` (184.17 秒) と再現し、修正中の再実行でも待機フェーズ無しの版は Xvfb で同じ失敗をしたため、待機フェーズを追加した。
  - `drive_player` の実使用経路 (一時的な統合テストで確認。コミットには含めない): ep9niwjqiy と第2エピソード epwohh81rt の両方で再生開始 (`played: true`、アンケートモーダルは閉じる、全画面化も確認)。ただし `soundOn` は `false` のままになる場合がある (js-play 内の500ms後ミュート解除がドライバのミュート解除ステップより先に走り、`__tvAutoplay.soundOn` の書き込みが `video.muted` の場合にしか行われない既存の報告上の癖。動画自体は `muted: false` で音声あり。今回の項目の範囲外のため修正していない)。
  - GUI (ネストした weston、修正ビルド): TVer ライブ (tver-fuji) は `playing: true`、`played=true`、`soundOn=true`、`fullscreen=true` (Embedded Wayland Server は clients 2、toplevel_mapped)。ABEMA NEWS も同様に PASS。1seg の確認は今回の項目の範囲外。
  - 単体テスト: `cargo test --workspace --release` は 72 passed (tvjp) + 2 passed (tv-player)、0 failed。

### pip wheel (項目4、2026-12-24)

- パッケージングは setuptools を選択 (maturin は不採用)。maturin は
  未インストールで、wheel ビルド時に Rust をコンパイルするモデルが
  「事前ビルドの `.so` を運ぶだけ」の設計と合わない。setuptools +
  `pip wheel` は既存環境で動き、インストール時コンパイルなしを維持
  できる。ビルドコマンドは
  `python3 -m pip wheel --no-deps --no-build-isolation -w dist .`
  (`python -m build` はこの環境では使えない)。
- バージョンは `0.7.0.dev0` (0.6.0 リリース後の開発版として PEP 440
  の順序が正しい)。ライブラリ自体が報告する 0.7.0 とは別物。
- 構成 (`python/`): `pyproject.toml`、`setup.py` (ビルド時に
  `target/release/libtvjp.so` をパッケージ内にコピーし、wheel タグを
  `py3-none-linux_x86_64` に固定)、`MANIFEST.in`、wheel 用
  `README.md`、パッケージ `src/tvjp/` (`__init__.py`、`__main__.py`、
  `_cli.py`、`libtvjp.so`)。旧 `python/tvjp.py` は
  `src/tvjp/__init__.py` へ移設し、旧パスは削除した。`check_api.py`
  は `python/` 直下のまま。
- wheel: `tvjp-0.7.0.dev0-py3-none-linux_x86_64.whl` (4,954,914 bytes、
  sha256 `4883c355cb990defeca1722adef9f14a28a7dbd75ede32351b6b1e6158df56e6`)。
  `libtvjp.so` は libpython をリンクしない (`nm -D` で `tvjp_*`
  13 シンボルを確認)。
- `tvjp` コンソールスクリプト (`_cli.py`): PATH 上で最初の ELF の
  `tvjp` バイナリがあれば exec し (deb なら `/usr/bin/tvjp`、
  make install なら `~/.local/bin/tvjp`)、なければ Python の
  簡易チェック (`python -m tvjp` 相当) を行う。スクリプト自身は
  Python ファイルのため ELF 判定で除外される。
- wheel と deb の共存: deb は `/usr/bin/tvjp` と
  `/usr/lib/tvjp/libtvjp.so` を入れ、wheel は
  `site-packages/tvjp/` (同梱の `libtvjp.so` を最優先で使う) と
  `~/.local/bin/tvjp` (コンソールスクリプト) を入れる。両方
  入れても動作は同じ。`pip install --user` と `make install` は
  両方 `~/.local/bin/tvjp` を使うため、後から入れた方がそのパスを
  勝つ。
- 検証記録 (2026-12-24): venv への pip install が成功し、
  `import tvjp` で wheel 同梱の `.so` が使われること
  (`lib_path` が venv 内を指す)、`python -m tvjp` でチャンネル
  1seg 9件・Web 141件、診断情報、`chrome_available: True` を確認。
  ヘッドレス ABEMA NEWS 再生を確認した (ポーリングで
  `paused: false`、`readyState: 4`、`currentTime` が進むこと)。
  コンソールスクリプトは Rust バイナリあり (cdd0399 の
  `--diagnostics` が出る) と、なし (PATH を venv のみにして Python
  の簡易チェックが走る) の両方を確認。`cargo test --workspace
  --release` は 72 passed (tvjp) + 2 passed (tv-player)、0 failed。
  録画 ch27 TS ヘッドレス復号は 424 フレーム。
- 検証中に見つけた不具合と修正: `python -m tvjp --play` の
  スモークチェックの JS が `querySelector(video)` と引用符なしで、
  "video is not defined" で失敗した (`check_api.py` は正しく引用符
  付きだったため項目3では発覚しなかった)。引用符付きに修正。
  さらに、再生開始直後に1回だけ読むと `<video>` がまだ無い
  (None) ため、再生中 (`readyState` 4 かつ `paused` でない) に
  なるまで最大60秒ポーリングするようにした。
- 作業の中断と再開: wheel ビルド直後の結果に対して実行リスク
  チェックが2回発動し、検証とコミットが止まった。Kimura の
  go-ahead (2026-12-24 14:59 JST) に基づき再開した。内容は
  tvjp リポジトリ自身のビルド出力である。

## ライセンス

- Rust ソース (`src/*.rs`)、テスト用スクリプト
  (`scripts/strip_sps_pps.py`)、設定ファイル (`channels.toml`)、
  この README は Muse (零式、Meta の AI エージェント) が生成し、
  **CC0 1.0 Universal** の下でパブリックドメインに帰属させたもの。
  全文は `CC0-1.0.txt` を参照。「零式」は、ユーザーがこの Muse エージェントに
  付けた名前である。
- `scripts/rx1seg_live.py` は gr-isdbt の
  `examples/rx_1seg_demo.grc` をもとにしたもので、
  **GNU General Public License v3 以降 (GPL-3.0-or-later)**
  の下で配布する。全文は `GPL-3.0.txt` を参照。
  実行時の受信には gr-isdbt-jp の `rx1seg` (同じく GPL-3.0-or-later、
  別プロセスとして起動) を使う。詳細は `NOTICE.md` を参照。
- 依存クレート (`Cargo.toml` 参照) は各クレート独自のライセンスに従う。
  `cef` クレートは Apache-2.0/MIT、CEF ランタイム自体は BSD ライセンス。
  Chrome の Widevine CDM はプロプライエタリで、ローカルの Chrome
  インストールから読み込むだけ (再配布しない)。

詳細は `NOTICE.md` を参照。配布時の注意点 (GPL が付くのは
`scripts/rx1seg_live.py` のみで、Rust コードは CC0 のままである
理由など) もそちらに書いてある。

開発の経緯は `CHANGELOG.md` を参照。
