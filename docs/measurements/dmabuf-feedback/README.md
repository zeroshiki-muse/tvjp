# dmabuf-feedback 計測資料

2027-01-01 の Chrome video-surface 調査と dmabuf-feedback 修正
（ブランチ `fix/dmabuf-feedback-mmap-tranche`、コミット `0973e25`）
の検証で得た実測サンプル。計測コードは現在 `surface-trace` feature
としてツリーにあり（`src/surface_trace.rs`、`src/wayland_embed.rs`
のフック）、tvjp-debug deb に `tvjp-surface-trace` として同梱されている。

## 何の資料か

- `surfaces/` — 修正前（main HEAD `31ce2aa` + 計測コードのみ）のサンプル。
- `surfaces-fixed/` — 修正後のサンプル（同じバイナリ条件・同じ計測方法）。
- 各 `SUMMARY.txt` がそのラウンドの要約。本文書はその要点を抜粋したもので、
  詳細な数値は各ランの `analysis.txt` / `trace.stats.txt` / `cpu.txt` を参照すること。

## 計測方法

- ホスト：実セッション Mutter (GNOME Shell 50.1, Wayland)、Intel Haswell iGPU。
  対照：nested headless weston 14.0.2 (GL renderer)。
- バイナリ：0.7.2 / 31ce2aa、wayland=true、Chrome 159.0.8154.107、
  chromedriver 159.0.8154.59。分離 HOME（`/tmp/surf-measure/home`）、
  CLI `--channels` + `--web`、SIGTERM 終了。合成入力なし。
  ライブの tvjp セッションには触れていない。
- チャンネル：`framelag`（無動画ベースライン 60 s）、`vidfull`
  （フルスクリーン 1280x720 testsrc2 30 fps 80 s）、`vidframe`
  （640x360 iframe 80 s）。`beacon.log` は動画ページの
  `requestVideoFrameCallback` ビーコン。
- 各ラン：`trace.csv`（passthrough 遅延トレース）、`trace.stats.txt`、
  `surface-trace.csv`（surface 別コミット記録）、`beacon.log`（動画のみ）、
  `analysis.txt`、`cpu.txt`（+ 生の `cpu.t0` / `cpu.t1`）、`fbprobe.txt`
  （feedback ログ抜粋）。`tvjp.log` は含めない（ビルドマシンのパスを含むため）。
- `surfaces-fixed/` の `*-r1/` は第1ラウンド（再現性確認用）。
  **r1 の `cpu.txt` は無効**：並行 CPU サンプラが SIGTERM と競合し、
  vidfull / vidframe の `cpu.t1` が空、framelag は wayland-embed / host
  を欠く。v2 はインラインサンプラ（SIGTERM 前に T1 取得）を使用しており、
  CPU の比較は v2 の `cpu.txt` のみを使うこと。
- **修正前の Mutter AF サンプルは存在しない**（修正前は passthrough が
  不作動だったため）。AF（descriptor → presented）の前後比較は直接できない。
  Weston AF（約 50.6 ms）は参考値のみ。CPU の前後比較も同様に不可
  （修正前の Mutter CPU ベースラインは測定されていない）。

## 主要な結論

- Chrome は動画を **TOPLEVEL surface（960x542 dmabuf）** に描く。
  動画サイズの subsurface はどのランにも存在しない。唯一の subsurface は
  起動時の一過性 494x59（(233,45)、最初の約 4.5 秒で約 50 コミット。
  無動画ベースラインにも同じく現れるので動画ではない）。
- 修正前：Mutter では dmabuf passthrough が全 surface で不作動。
  host dmabuf-feedback の format table の fd オフセットが末尾
  （offset_before=2560, size=2560, bytes_read=0）にあり、0 ペアしか読めず
  HostPassthrough が RGBA テクスチャ経路にフォールバックしていた。
  Mutter は 160 format を広告しているが tvjp は読めていなかった
  （SCM_RIGHTS の shared-offset 問題。weston は fd を 0 に巻き戻すが
  Mutter はしない）。
- 修正後（フェーズ 6 検証、以下すべて確認済み）：fd offset 2560 でも
  160 エントリ読める、supported が空でない、動画 descriptor の
  format / modifier が supported に含まれる、HostPassthrough active、
  host buffer create 成功＋Created イベント、failed=0、Chrome 動画が
  passthrough 経路に（toplevel 100%：framelag 3339/3339、vidfull 1829/1829、
  vidframe 1977/1977）、動画フレームで RGBA readback が実行されなくなる
  （toplevel route=rgba 0 件）。

## 前後比較の要約（フェーズ 7、同じ動画で比較）

| 指標 | 修正前 | 修正後 |
| --- | --- | --- |
| toplevel passthrough 率 | 0% | 100%（3339/3339、1829/1829、1977/1977） |
| toplevel RGBA 率 | 100% | 0% |
| toplevel read_buffer 時間（平均） | 2355 us / 2771 us / 2741 us（framelag / vidfull / vidframe） | read なし（passthrough desc 平均 2.1–2.4 us、commit total 平均 16–18 us） |
| glReadPixels 実行回数（= toplevel rgba commits） | 3453 / 1675 / 1809 | 0 / 0 / 0 |
| 再生中フレームレート | 26.9/s | 29.2/s（ソース 30 fps） |
| GUI CPU（"tvjp" スレッド） | 測定なし | 8.0% / 6.9% / 7.1% |
| Embedded Server CPU（"wayland-embed"） | 測定なし | 2.3% / 2.2% / 2.2% |
| wayland-host スレッド | 測定なし | 1.0% / 0.7% / 0.7% |
| tvjp プロセス合計 CPU | 測定なし | 13.3% / 11.5% / 11.7% |
| EF commit → presented（平均） | n/a | 49.1 ms / 49.4 ms / 49.4 ms（Mutter 3 フレームパイプライン） |
| AF descriptor → presented（平均） | n/a（修正前 Mutter では passthrough 不作動） | 68.5 ms / 61.8 ms / 62.3 ms |
| discarded | n/a | 228/3339 (6.8%)、2/1829 (0.1%)、11/1977 (0.6%) |

約 2.7 ms/frame の readback は動画フレームでは消滅したが、**総遅延が
2.7 ms 減ったことと同一視しないこと**。AF は EF 約 49.4 ms + AB 約 8.6 ms
が支配的で、2.7 ms の節約は AF の約 4% であり、AF の減少として識別できない。

## 計測コードの変更点（資料と現行ツリーの差分）

資料のサンプルは調査時の計測コード（`publish_rgba` が
`(read, materialize, blit)` を返す版）で取られた。現行ツリーでは
`publish_rgba` は元の `()` シグネチャに戻し、呼び出し側で `Instant`
計測する形に変更されたため、現行の `tvjp-surface-trace` では `read_us`
は `publish_rgba` 呼び出し全体の時間、`materialize_us` / `blit_us` は
常に 0 になる。CSV の列構成は同じ（22 列）。サンプルの per-step 値は
この変更前のものであることに注意。

`wayland_host.rs` の feedback イベント debug ログは修正ブランチの一部
として残っている（無条件の debug レベルログ、`RUST_LOG` で無効化可）。

## ファイル一覧

- `surfaces/SUMMARY.txt` — 修正前サンプルの要約。
- `surfaces-fixed/SUMMARY.txt` — 修正後サンプル（フェーズ 6・7）の要約。
- 各ラン dir の中身は上記「計測方法」参照。`*-r1/` は再現性確認用の第 1 ラウンド。
- 個人情報：ユーザーのホームパス、IPv6 アドレス、ユーザー名@ホスト、
  ホスト名は含まない
  （コピー前に grep で確認。`surfaces-fixed/SUMMARY.txt` のホスト名言及
  1 件は「the test host」に置き換え済み。`fbprobe.txt` /
  `run-all-fx*.log` に現れる `/tmp/surf-measure/home` は分離テスト用
  HOME であり個人パスではない）。

## 未検証・未測定

- 修正前 Mutter CPU、修正前 Mutter AF（上記の通り比較不可）。
- CD（Created → GUI pickup）の二峰性のメカニズム（Mutter で <1 ms か
  ~15–17 ms かの二峰。動画ランは <1 ms が多い）。調査・修正なし。
- 494x59 subsurface の正確な Chrome UI 上の正体（動画ではないことのみ確認）。
- 実デスクトップでの確認、長時間セッション、CEF ランタイム。
