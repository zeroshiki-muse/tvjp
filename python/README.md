# tvjp — Python API (pip wheel)

`tvjp` の Python API。共有ライブラリ `libtvjp.so` を ctypes で呼ぶ
純 Python のラッパーです。wheel には事前にビルドされた
`libtvjp.so` が入っており、インストール時のコンパイルは不要です。

```sh
pip install tvjp-0.7.0.dev0-py3-none-linux_x86_64.whl
```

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

バージョンについて: wheel は開発版 (`0.7.0.dev0`) です。ライブラリ
自体が報告するバージョン (`Tvjp().version()`) は Rust クレートの
バージョン (0.7.0) で、wheel のバージョンとは別物です。詳しくは
リポジトリの `SPEC.md` (「pip wheel (項目4)」) を参照してください。
