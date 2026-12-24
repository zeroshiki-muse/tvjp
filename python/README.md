# tvjp — Python API (pip wheel)

tvjp is an app for watching 1seg terrestrial broadcasts and internet TV / live streams in a single window. It shows 1seg broadcasts received with RTL-SDR + gr-isdbt-jp (rx1seg) in real time, together with web channels such as R Channel, TVer Live, ABEMA, YouTube Live, NHK ONE (NHK G / NHK E), TBS FREE, Niconico Live, and Twitch. The GUI app itself is distributed as a deb package (available from the [GitHub releases page](https://github.com/zeroshiki-muse/tvjp/releases)).

This package is the Python API for tvjp. It is a pure-Python wrapper that calls the shared library `libtvjp.so` via ctypes, letting you operate the app's engine (channel listing, playback, diagnostics) from Python. You can fetch channels and play headlessly with the Python API alone, without the GUI app.

```sh
pip install tvjp
```

This installs the 0.7.1 manylinux wheel published on PyPI. The wheel ships a prebuilt `libtvjp.so`, so no compilation is needed at install time.

Requirements: Python >= 3.9, Linux x86_64, glibc 2.28+. Web playback requires Google Chrome; chromedriver is downloaded automatically on first use. Watching 1seg additionally requires FFmpeg and rx1seg (gr-isdbt-jp). None of these are included in the wheel.

```python
from tvjp import Tvjp

tv = Tvjp()
print(tv.version())        # {"version": "0.7.1", ...}
print(tv.channels())       # 1seg + web channel list
print(tv.diagnostics())    # same content as tvjp --diagnostics
with tv.play("abema-news") as s:
    print(s.state())
    print(s.eval("return document.title"))
```

The `tvjp` command launches the Rust tvjp binary if it is installed, and otherwise runs a simple Python check (version, channel list, diagnostics). Both `pip install --user` and `make install` use `~/.local/bin/tvjp`, so installing into a venv is recommended. It can coexist with the deb (`/usr/bin/tvjp`).

For details, see `SPEC.md` ("共有ライブラリ libtvjp と Python API") in the GitHub repository: https://github.com/zeroshiki-muse/tvjp

---

## 日本語

tvjp は、ワンセグ放送とインターネットTV・ライブ配信を同じ画面で見るためのアプリです。RTL-SDR + gr-isdbt-jp (rx1seg) で受信したワンセグ放送をリアルタイムで表示し、Rチャンネル、TVer ライブ、ABEMA、YouTube Live、NHK ONE (NHK G / NHK E)、TBS FREE、ニコニコ生放送、Twitch などの Web チャンネルも同じ画面で見られます。GUIアプリ本体は deb パッケージで配布しています（[GitHubのリリースページ](https://github.com/zeroshiki-muse/tvjp/releases)から入手できます）。

このパッケージは tvjp の Python API です。共有ライブラリ `libtvjp.so` を ctypes で呼ぶ純 Python のラッパーで、アプリ本体のエンジン（チャンネル取得、再生、診断）を Python から操作できます。GUIアプリ本体がなくても、Python API だけでチャンネル取得やヘッドレス再生ができます。

```sh
pip install tvjp
```

PyPI に公開されている 0.7.1 の manylinux wheel がインストールされます。wheel には事前にビルドされた `libtvjp.so` が入っており、インストール時のコンパイルは不要です。

要件: Python >=3.9、Linux x86_64、glibc 2.28+。Web 再生には Google Chrome が必要で、chromedriver は初回利用時に自動でダウンロードされます。1seg 視聴には FFmpeg と rx1seg (gr-isdbt-jp) が別途必要です。いずれも wheel には含まれません。

```python
from tvjp import Tvjp

tv = Tvjp()
print(tv.version())        # {"version": "0.7.1", ...}
print(tv.channels())       # 1seg + Web チャンネル一覧
print(tv.diagnostics())    # tvjp --diagnostics と同じ内容
with tv.play("abema-news") as s:
    print(s.state())
    print(s.eval("return document.title"))
```

`tvjp` コマンドは、Rust の tvjp バイナリがインストールされていればそれを起動し、なければ Python の簡易チェック (バージョン・チャンネル一覧・診断情報) を実行します。`pip install --user` と `make install` はどちらも `~/.local/bin/tvjp` を使うため、venv に入れることを推奨します。deb (`/usr/bin/tvjp`) とは共存できます。

詳しくは GitHub リポジトリ https://github.com/zeroshiki-muse/tvjp の `SPEC.md` (「共有ライブラリ libtvjp と Python API」) を参照してください。
