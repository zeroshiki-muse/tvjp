English version: [README.en.md](README.en.md)

# TVJP — Television Viewer for Japanese Programs

ワンセグ放送とインターネットTV・ライブ配信を同じ画面で見るためのアプリです。
RTL-SDR + gr-isdbt-jp (rx1seg) で受信したワンセグ放送をリアルタイムで表示し、
Rチャンネル、TVer ライブ、ABEMA、YouTube Live、NHK ONE (NHK G / NHK E)、
TBS FREE、ニコニコ生放送、Twitch などの Web チャンネルも同じ画面で見られます。

開発者向けの詳細仕様は [SPEC.md](SPEC.md) を参照してください。

## 必要なもの

- Ubuntu 26.04 (検証環境)。Google Chrome の Linux 版は公式には x86_64 のみです
- ワンセグ視聴には RTL-SDR ドングル、FFmpeg、gr-isdbt-jp 1.1 以降が必要。
  FFmpeg や rx1seg がなくても TVJP 自体は起動し、Web チャンネルは視聴できます
  (ワンセグのみ利用不可になります)
- Web チャンネルにはブラウザ (Google Chrome または chromium-browser)
  と chromedriver が必要です。Google Chrome がない場合は chromium-browser
  を使うフォールバックがありますが、chromium-browser には Widevine CDM
  がないため、TVer / ABEMA / NHK ONE などの DRM 保護ストリームは
  再生できません

## インストール

### deb パッケージで入れる（GUIアプリ本体・推奨）

GitHub のリリースページ (https://github.com/zeroshiki-muse/tvjp/releases)
から `tvjp_0.7.2-1_amd64.deb` をダウンロードして:

```sh
sudo dpkg -i tvjp_0.7.2-1_amd64.deb
```

deb は次を入れます: バイナリ (`/usr/bin/tvjp`、旧名 `tv-viewer` は
シンボリックリンク)、ワンセグ再生部 (`/usr/lib/tvjp/libtvjp_oneseg.so`)、
ランチャー、アイコン、設定の既定 (`/usr/share/tvjp/channels.toml`)。
初回起動時に設定の既定が `~/tvjp/channels.toml` にコピーされ、以後は
そちらを使います (アップグレードで上書きされません)。

ワンセグ視聴には、別途 FFmpeg のライブラリと gr-isdbt-jp が必要です
(deb の Suggests)。FFmpeg のライブラリは apt で入れられます:

```sh
sudo apt install libavformat62 libavcodec62 libavdevice62 libswscale9 libswresample6 libavutil60
```

gr-isdbt-jp は apt リポジトリにないため、GitHub のリリースページから
deb を入れてください。chromedriver は deb に同梱されていません。
インストール済みの Chrome に合うものを自動でダウンロードします。
詳しい設計は [SPEC.md](SPEC.md) を参照してください。

インストール後はアプリメニューから「TVJP - Television Viewer for Japanese
Programs」を選んで起動できます。

### pip で入れる（Python API）

PyPI から pip でインストールできます。

```sh
pip install tvjp
```

manylinux wheel (Python 3.9+、Linux x86_64、glibc 2.28+) で、
事前にビルドされた `libtvjp.so` を同梱しているためインストール時の
コンパイルは不要です。Python API (`import tvjp`) と `tvjp` コマンド
が使えるようになります。

```sh
python -m tvjp          # バージョン・チャンネル一覧・診断情報の確認
python -m tvjp --play abema-news   # ヘッドレス再生の確認
```

`tvjp` コマンドも使えます。Rust バイナリがインストール済みなら
そちらを実行し、なければ Python の簡易チェックを行います。
wheel と deb は共存できます (deb は `/usr/bin/tvjp`、pip は
`~/.local/bin/tvjp` に入ります)。`pip install --user` と
`make install` は両方 `~/.local/bin/tvjp` を使うため、後から
入れた方がそのパスを勝ちます。ソースから wheel をビルドする手順は
`SPEC.md` の「pip wheel (項目4)」を参照してください。

### ソースからビルド＆インストール（`make install`）

ソースからビルドしてインストールする場合は:

```sh
cd ~/tvjp
make install   # ~/.local/bin に入ります (sudo 不要)
```

`make install` は次を入れます:

- バイナリ: `~/.local/bin/tvjp`
- ワンセグ再生部: `~/.local/lib/tvjp/libtvjp_oneseg.so`
- ランチャー: `~/.local/share/applications/tvjp.desktop`
- アイコン: `~/.local/share/icons/hicolor/scalable/apps/tvjp.svg`
- 設定: `~/.local/bin/channels.toml` (初回のみ。2回目以降は上書きしないため、
  画面で保存した設定が消えません)

Web チャンネル用の chromedriver は `make install` では入りません。
インストール済みの Chrome に合うものを、初回利用時に Chrome for Testing
から自動でダウンロードします
(`~/.cache/selenium/chromedriver/linux64/<バージョン>/chromedriver`)。
手動で `~/.local/bin/chromedriver` に置いたものが合えば、そちらが優先されます。

ダウンロードした chromedriver のチェックサム検証は既定では行いません（展開後の
`--version` によるメジャー確認のみ）。検証を有効にするには
`TVJP_VERIFY_CHROMEDRIVER=1` を指定します。有効時は、ダウンロードした zip の
サイズと MD5 を Google Cloud Storage が公開するオブジェクトのメタデータと照合し、
zip の SHA-256 もログに記録します。不一致の場合はダウンロードを削除してエラーに
します。なお Chrome for Testing は SHA-256 を公開していないため、SHA-256 自体との
照合はできません（詳細は SPEC.md の「Webチャンネル」節を参照）。

インストール後はアプリメニューから「TVJP - Television Viewer for Japanese
Programs」を選んで起動できます。`~/.local/bin` が PATH に入っていない
場合は、再ログインするか `~/.profile` を確認してください。

システム全体に入れる場合 (sudo が必要):

```sh
sudo make install PREFIX=/usr/local
```

アンインストール:

```sh
make uninstall   # PREFIX/DESTDIR を指定した場合は同じものを付けてください
```

アンインストールしても `channels.toml` (GUI で保存した音声モード等の設定)
は残ります。不要な場合は手動で削除してください。

## 起動方法

```sh
# ライブ視聴 (ch27 NHK G で自動起動)
tvjp

# 録画した TS ファイルの再生
tvjp --file <録画TSファイル>
```

デスクトップで使う場合: インストール後はアプリメニューから起動できます。
初回起動・チャンネル切替から映像が出るまで 10〜25 秒ほどかかります
(受信の立ち上がりと放送信号の同期のため)。音声は既定の音声出力
(48kHz ステレオ) から出ます。

## 使い方

### チャンネルの選び方

画面左のチャンネルリストから見たいチャンネルを選びます。
ワンセグは ch18 tvk / ch20 TOKYO MX / ch21 フジ / ch22 TBS /
ch23 テレ東 / ch24 テレ朝 / ch25 日テレ / ch26 NHK E / ch27 NHK G
の 9ch、Web チャンネルは Rチャンネル、TVer ライブ、ABEMA、
YouTube Live、NHK ONE、TBS FREE、ニコニコ生放送、Twitch などです。
ステータスバーの ■ / ▶ ボタンで再生の停止・再開ができます（ワンセグ・Web共通）。再生中は ■、停止中は ▶ です。その左右の |◀◀ / ▶▶| でチャンネルを切り替えられます。再生が始まるまでは読み込み中表示（⏳）になります。

### メディアキー

キーボードのメディアキー（⏹ ▶️ ⏭ ⏮）や GNOME のメディアコントロール、`playerctl` からも操作できます（MPRIS、D-Bus 名 `org.mpris.MediaPlayer2.tvjp`）。⏹ が停止、▶️ が再開、⏭ / ⏮ が同じジャンルでの次 / 前のチャンネルへの切替です。ワンセグ・Web共通です。詳しくは `SPEC.md` の「メディアキー (MPRIS)」を参照してください。

### ジャンル

画面上部の「ジャンル:」ラジオボタンで選んだジャンルだけがチャンネル
リストに表示されます。既定は「総合」です。ジャンルは 11 個あります:
総合、ニュース、スポーツ、情報、ドラマ、音楽、アニメ、教養、趣味、
VTuber、年齢制限。ジャンルのないチャンネル (ワンセグ全チャンネルなど)
は「総合」に入ります。ワンセグ (地デジ) は「総合」のときだけ表示されます。

### ワンセグ視聴

チャンネル名の前に受信状態が表示されます: 緑の ● がロック中
(受信できている)、黄の ○ が同期中です。

### Web チャンネル視聴

Web チャンネルは実 Google Chrome (または chromium-browser) で開きます。
Chrome は別ウィンドウですが、タイル領域にぴったり重ねて表示されるので、
見た目上はタイルに埋め込まれているように見えます。操作 (再生・
ログイン) は Chrome のウィンドウで行い、映像と音声は Chrome の
ウィンドウから出ます。音量は画面下部のステータスバーでも変えられます
(「音量」を参照)。

チャンネルに切り替えると自動で再生され、動画はウィンドウ内で全画面に
なります (Chrome ウィンドウ自体は通常のウィンドウのままです)。

F11キーでアプリ全体を全画面にできます。ステータスバーの ⛶ ボタンでも
切り替えられます。チャンネル一覧やステータスバーも隠れて映像だけに
なります。もう一度F11で元に戻ります (詳しくは
SPEC.md の「全画面表示 (F11キー)」を参照)。

Wayland デスクトップ (GNOME など) では、tvjp 内の Embedded Wayland Server で Chrome をタイルに埋め込んで表示します (0.6.0 から `wayland` feature が既定で有効。`make install FEATURES=wayland` は不要になった。`--no-default-features` でビルドした場合は Wayland で Chrome は連動しません)。

- NHK ONE はアカウント登録 (ログイン) が必要な場合があります。
  ログインは Chrome のウィンドウの中で行います。ログイン情報
  (Cookie) は保存されるので、次回からはそのまま見られます
- TVer / ABEMA はログイン不要です。ABEMA は初回に無料視聴の
  アンケートが出ることがあります
- ログインが必要な機能 (コメント投稿など) もブラウザの中でそのまま
  ログインできます
- chromium-browser では DRM 保護ストリーム (TVer / ABEMA / NHK ONE)
  は再生できません。Google Chrome を使うと再生できます

### 音声モード

二重音声 (主音声/副音声) の番組では、画面上部の「音声: 主音声 /
副音声 / ステレオ」で切り替えられます。切り替えは再起動なしで
次の音声から反映され、選択は保存されて次回起動時にも使われます。

### 音量

画面下部のステータスバー右端に音量調節があります: スピーカーボタンと
スライダーで、再生中のソース (ワンセグ / Web) の音量を変えられます。
スピーカーボタンをクリックするとミュートのオン/オフが切り替わります。
音量の数値はスライダーにホバーすると表示されます。設定は
`channels.toml` の `volume` / `muted` に保存され、次回起動時にも
使われます。

### チャンネル更新ボタン

画面上部の「チャンネル更新」ボタンを押すと、各サイトから最新の
チャンネル一覧を取得して `channels.toml` を書き換えます。
ABEMA の編成は頻繁に変わるため、チャンネルが増減したときはこの
ボタンで更新してください。YouTube Live ニュースもこのボタンで
ライブ中のニュースチャンネルごとに展開されます。

### Python API

チャンネル一覧の取得、再生の開始・停止、チャンネル更新、診断情報の
取得を Python から行えます。ジャンル一覧、ID 指定でのチャンネル取得、
設定の読み取り、音声モードの設定、ブラウザのバージョン確認、再生中の
一時停止・再開・ミュート・音量・動画クリック、同じジャンルでの
次の・前のチャンネルへの移動もできます。共有ライブラリ
`libtvjp.so` を ctypes で呼ぶ純 Python のラッパーです
(`python/src/tvjp/__init__.py`)。使い方は `SPEC.md` の「共有ライブラリ
libtvjp と Python API」を参照してください。インストールは「インストール」
節の「pip で入れる（Python API）」を参照してください。

## トラブルシューティング

- **映像が出るまで 10〜25 秒かかる**: 正常です。受信の立ち上がりと
  放送信号の同期に時間がかかります
- **ワンセグが「利用できません」と表示される**: FFmpeg または rx1seg
  が見つかっていません。FFmpeg がない場合はワンセグのみ利用不可で、
  Web チャンネルは視聴できます。rx1seg がない場合は gr-isdbt-jp を
  インストールするか、`ISDBT_RX1SEG` で rx1seg の場所を指定してください
- **Web チャンネルが開かない**: chromedriver が見つかっていない
  可能性があります。`tvjp --diagnostics` で `chromedriver` と
  `selenium_chrome` を確認してください。chromedriver は同梱されて
  いません。インストール済みの Chrome に合うものが初回利用時に自動で
  ダウンロードされます（ネットワーク接続が必要です）。ユーザーごとに
  自分のキャッシュへダウンロードされるため、別ユーザーでも使えます。
  ダウンロードできない場合は `~/.local/bin/chromedriver` に合う
  バージョンを手動で置いてください。Google Chrome のバージョンと
  chromedriver のメジャーバージョンが合っていることも確認してください。
  `/tmp` がいっぱいの場合も Chrome のセッション作成が失敗します
  (`failed to write prefs file` と出る場合は `/tmp` を空けてください)
- **Chrome のウィンドウが tvjp の下に隠れる**: 親ウィンドウをクリック
  すると Chrome が下に隠れることがあります。Chrome のウィンドウを
  クリックするか、チャンネルを切り替え直すと再表示されます
- **TVJP を終了しても Chrome が残る**: TVJP が起動した Chrome は
  終了時に一緒に終了します。残っている場合は手動で終了してください。
  ユーザーが自分で開いた Chrome は TVJP では終了しません
- **NHK ONE で「アカウント登録のお願い」と表示される**: ライセンスが
  必要な番組です。Chrome のウィンドウでログインすると再生できます

詳しい制限事項や動作の仕組みは [SPEC.md](SPEC.md) を参照してください。

## サイト運営者の皆様へのお願い (Chromium / Chrome on Linux 対応について)

TVJP は、Chromium (CEF) と実 Google Chrome (Selenium 経由) を使って
正規の Web サイトを視聴するためのアプリです。視聴自体は正規の配信を
そのまま見るもので、ダウンロードや録画、広告の除去などは行いません。

それにもかかわらず、Linux 上の Chromium や Chrome では「このブラウザ
では再生できません」と表示されたり、再生が始まらなかったりするサイト
があります。このため TVJP には、サイトごとに User-Agent を変える
苦肉の策を入れていますが、これは DRM やコーデックの問題を解決する
ものではありません。何より、視聴者が自分の環境を偽らなければ見られない
状態は、運営者の皆様にとっても本意ではないはずです。

つきましては、Linux 上の Chromium / Chrome からの正規の視聴に対応して
いただけますよう、お願い申し上げます。対応していただければ、この偽装の
仕組みは不要になります。

このお願いに関する法的な立場の表明 (著作権法第20条第2項第3号の理解)
を含む全文は [SPEC.md](SPEC.md) を参照してください。

## ライセンス

- Rust ソース、設定ファイル (`channels.toml`)、この README は
  Muse (零式、Meta の AI エージェント) が生成し、
  **CC0 1.0 Universal** の下でパブリックドメインに帰属させたものです。
  全文は `CC0-1.0.txt` を参照してください
- `scripts/rx1seg_live.py` は **GNU General Public License v3 以降
  (GPL-3.0-or-later)** の下で配布します。全文は `GPL-3.0.txt` を参照
  してください。実行時の受信には gr-isdbt-jp の `rx1seg` (同じく
  GPL-3.0-or-later、別プロセスとして起動) を使います
- 依存クレートは各クレート独自のライセンスに従います。Chrome の
  Widevine CDM はプロプライエタリで、ローカルの Chrome インストール
  から読み込むだけ (再配布しません)

詳細は `NOTICE.md` を参照してください。開発の経緯は `CHANGELOG.md` を
参照してください。
