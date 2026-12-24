# tvjp — Python API (pip wheel)

tvjp は、ワンセグ放送とインターネットTV・ライブ配信を同じ画面で見るためのアプリです。RTL-SDR + gr-isdbt-jp (rx1seg) で受信したワンセグ放送をリアルタイムで表示し、Rチャンネル、TVer ライブ、ABEMA、YouTube Live、NHK ONE (NHK G / NHK E)、TBS FREE、ニコニコ生放送、Twitch などの Web チャンネルも同じ画面で見られます。GUIアプリ本体は deb パッケージで配布しています（[GitHubのリリースページ](https://github.com/zeroshiki-muse/tvjp/releases)から入手できます）。

このパッケージは tvjp の Python API です。共有ライブラリ `libtvjp.so` を ctypes で呼ぶ純 Python のラッパーで、アプリ本体のエンジン（チャンネル取得、再生、診断）を Python から操作できます。GUIアプリ本体がなくても、Python API だけでチャンネル取得やヘッドレス再生ができます。

```sh
pip install tvjp
```

PyPI に公開されている 0.7.0 の manylinux wheel がインストール
されます。wheel には事前にビルドされた `libtvjp.so` が入っており、
インストール時のコンパイルは不要です。

要件: Python >=3.9、Linux x86_64、glibc 2.28+。Web 再生には
Google Chrome が必要で、chromedriver は初回利用時に自動で
ダウンロードされます。1seg 視聴には FFmpeg と rx1seg
(gr-isdbt-jp) が別途必要です。いずれも wheel には含まれません。

```python
from tvjp import Tvjp

tv = Tvjp()
print(tv.version())        # {"version": "0.7.0", ...}
print(tv.channels())       # 1seg + Web チャンネル一覧
print(tv.diagnostics())    # tvjp --diagnostics と同じ内容
with tv.play("abema-news") as s:
    print(s.state())
    print(s.eval("return document.title"))
```

`tvjp` コマンドは、Rust の tvjp バイナリがインストールされて
いればそれを起動し、なければ Python の簡易チェック (バージョン・
チャンネル一覧・診断情報) を実行します。`pip install --user` と
`make install` はどちらも `~/.local/bin/tvjp` を使うため、venv
に入れることを推奨します。deb (`/usr/bin/tvjp`) とは共存できます。

詳しくは GitHub リポジトリ https://github.com/zeroshiki-muse/tvjp
の `SPEC.md` (「共有ライブラリ libtvjp と Python API」) を参照
してください。
