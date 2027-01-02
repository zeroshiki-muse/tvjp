# CHANGELOG — TVJP 開発の経緯

## Unreleased

- dmabuf 広告をホスト feedback との積集合に変更（0.7.3 回帰の根本修正）：0.7.3 では embedded server が Intel X_TILED を無条件で Chrome に広告し、Mutter-on-NVIDIA 環境で Chrome がそれを選んで host present と EGL readback の両方が塞がり Web が表示されなかった。広告する (format, modifier) を、ホストの dmabuf feedback（H）と自前 EGL の `eglQueryDmaBufModifiersEXT`（E）の積集合のうち ARGB/XRGB8888 に絞り、LINEAR／INVALID は常に広告する。feedback 到着前は LINEAR＋INVALID のみ、到着後に積集合へ更新する二段構え（広告は増えるだけで、Chrome が既に確保したバッファは有効なまま）。`present()` の supported 判定はもともと H を見ており、広告と同一出所になった。あわせて dmabuf feedback 送信ログを info 化（広告内容つき）、EGL readback の FBO／glReadPixels 失敗を初回のみ warn に上げた（`present()` 失敗は従来から warn）。NVIDIA 環境での効果は未検証。
- dmabuf feedback の main_device をホストのものに変更（0.7.3 回帰の第二段階）：修正 35649c5 で広告する modifier の積集合化は効いた（X_TILED が消え Chrome は LINEAR を選択）が、ホストの main_device（デスク機では renderD129・NVIDIA）ではなく自前の先頭 render ノード（renderD128・Intel 側）を Chrome への main_device として送っていたため、Chrome が Intel 側に確保したバッファを Mutter（NVIDIA）も自前 EGL（NVIDIA）も import できず、host import failed（serial 1）と EGL readback の FBO incomplete（0x8cd6／0x502）の両方が起きて Web が表示されなかった。ホスト feedback の main_device を Chrome への feedback の main_device／tranche target として送るようにし（feedback 更新時に再送、単一 GPU では従来と同一ノードのため動作不変）、あわせて feedback 送信ログに device（dev_t hex）を、EGL modifier 問い合わせに EGL vendor の debug ログを追加した。NVIDIA 環境での効果は未検証（Chrome が feedback 更新で GBM デバイスを切り替えるかは実機確認が必要）。
- dmabuf readback のフォールバック強化（同・第三段階）：上記の main_device 修正に加え、(1) Chrome への初回 feedback 送信時にもホストデバイスを解決するようにし（従来は maybe_refresh 経由の再送のみで、初回 feedback が renderD128 のままになるレースがあった）、(2) EGL readback のコンテキストを ES 3 優先・ES 2 フォールバックにした（XRGB8888＝RGB8 は ES 2 では color-renderable ではなく、厳格な実装では FBO が 0x8cd6 で incomplete になる。ES 3 では RGB8 は renderable）。(3) `glEGLImageTargetTexture2DOES` 直後に `glGetError` を確認し、import 成功・texture 化失敗（0x502）を FBO incomplete と切り分けられるようにした。NVIDIA 環境での効果は未検証。

## 0.7.3 (2027-01-02)

- Mutter（GNOME）で dmabuf パススルーが有効にならない問題を修正：ホストの zwp_linux_dmabuf_feedback_v1.format_table は fd 経由で届くが、Mutter は書き込み後の offset（2560）をそのままにして送るため、従来の File::read_to_end() は 0 バイトしか読めず supported が 0 件になっていた。読み取りを mmap（PROT_READ・MAP_PRIVATE・offset 0・length size）に変え、size が 16 の倍数であること・ファイル長が size 以上であることを検証し、失敗時は空集合として警告する（正常扱いしない）。あわせて tranche の解析を実装：format_table は索引表で、tranche_formats の u16 index を照合して実際に広告された format/modifier だけを supported に入れる（従来の「全エントリを supported へ追加」は仕様上正しくない）。解決規則は main-device tranche の和集合、なければ全 tranche の和集合、tranche がなければ全テーブル（従来動作）。surface feedback と default feedback を比較した結果、同一だったため get_default_feedback() を維持。Mutter 実機での検証（frame-lag 60 秒・vidfull 80 秒・vidframe 80 秒）：format_table 2560 バイト・160 エントリを読め、supported 160 pairs、動画の format 0x34325241／modifier 0x100000000000001 が含まれ、toplevel は全ランで passthrough 100%（3339/3339・1829/1829・1977/1977）、toplevel の RGBA 読み戻しは 0 件（修正前は平均約 2.7ms/フレーム）、failed 0。AF は EF 約 49.4ms（Mutter の 3 フレームパイプライン）が支配的で、修正前の Mutter AF サンプルがないため AF の前後比較はできない。テスト：wayland_host に 13 件（offset 0／offset=size／mmap 失敗／size 非倍数／複数 tranche／重複 pair／不正 index／empty table／Mutter・weston の実測 fixture 再現）を追加。
- zbus 5.19.0→5.19.3、zvariant 5.15.1→5.15.3 へ bump（zbus_macros・zvariant_utils も同系で更新）。RUSTSEC-2026-0724／-0740（zbus）・RUSTSEC-2026-0741（zvariant）で CI の cargo audit が失敗していたため。ローカルで cargo audit を実行し、対象の3件が消え、exit 0 になることを確認。
- dmabuf パススルーの CD 遅延を改善：logic() 内の最初の poll_created() は present() より先に走るため、作成完了したバッファが次のフレームまで回収されず CD 平均 25.1ms あった。ui() の末尾でもう一度 poll_created() を呼ぶようにし、同フレーム内で回収するようにした（logic() 末尾での再 poll は改善なし：CD 平均 25.1ms のまま）。測定結果（nested weston headless + GL renderer + frame-lag ページ、45 秒）：CD 平均 25.1ms→2.1ms（中央値 25.1ms→0.07ms、p95 は 25.7ms→24.3ms の二峰性）、AF 平均 76.1ms→50.7ms。作成完了が ui() の poll に間に合わなかった約 8% のフレームは次フレームの poll で回収され、直後に次のフレームで上書きされるため discarded が 9→144 件に増えた（表示されるフレームは約 25ms 新しくなる）。あわせて presentation feedback の refresh・seq・flags をトレース CSV に記録するようにした（`fb_refresh_ns,fb_seq,fb_flags`）。EF の原因調査（weston-debug timeline 併用）：EF 平均 41.0ms は commit→repaint 開始 24.7ms＋repaint 開始→提示 16.3ms で、GPU レンダリングは中央値 2.3ms と小さい。commit は repaint の damage flush 直後（中央値 0.7ms 後）に到着して次の repaint まで約 1 周期待たされ、repaint 自体も開始から提示まで約 16.3ms かかる固定パイプラインで、60Hz グリッドへの量子化はない（begin の位相は一様）。refresh は 16666666ns で一定、flags は全て 0x0（vsync なし）、seq は常に 0（headless バックエンドは提示シーケンスを持たない）。
- dmabuf パススルーのフレーム単位遅延計測を追加（新規 `src/passthrough_trace.rs`、`TVJP_PASSTHROUGH_TRACE` で ON/OFF）。記述子受信（A）→ホスト import 要求（B）→作成完了（C）→GUI 回収（D）→surface commit（E）→presentation feedback（F）を frame_id ごとに CSV に記録し、終了時に区間ごとの平均・中央値・p90/p95/p99・最小・最大と件数を `<csv>.stats.txt` に出す。F はホストの `wp_presentation` で測り、presentation clock は `clock_id` で確認して CLOCK_MONOTONIC / MONOTONIC_RAW / BOOTTIME に対応（weston は MONOTONIC_RAW）。計測のみでパススルー動作は不変。測定結果（nested weston headless + GL renderer + frame-lag ページ、45 秒）：AB 平均 9.4ms、BC 0.24ms、CD 25.1ms、DE 0.03ms、EF 41.3ms、AF 平均 76.0ms。CD が GUI の1周期分あるのは update() 内で poll_created が present より先に走るためで、EF はホストコンポジタのパイプライン深さ。性能改善は別課題。
- 動画タイル上のカーソル自動非表示：ポインタが動画（Web・1seg）の上で 3 秒止まるとホストカーソルが消え、動かす・クリックする・スクロールするとすぐ戻る（`src/cursor_idle.rs`、`CURSOR_HIDE_IDLE`）。消す方法は egui の `CursorIcon::None`（egui-winit が `set_cursor_visible(false)` にする）で、表示中の形状は Web では Chrome の cursor-shape-v1 要求（入力欄では I ビーム）のまま、1seg では既定のまま。タイル外では非表示にならない。デバッグ状態ファイルに `cursor_hidden` を追加し、プローブから読めるようにした。単体テストでタイマーの発火・再表示・タイル外リセットを確認。
- GUI の描画周期の内訳を測る計測コードを追加（`instrument` feature、Tracy）。`cargo build --features instrument` で有効化すると、logic / drain_events / tex_upload / chrome / ui の zone とフレームマークを localhost:8086 に出し、`tracy-capture` で取得して `tracy-csvexport` で zone ごとの数値を出せる。既定ビルドは不変（依存もコンパイルされない）。測定結果（nested weston＋frame-lag ページ、loadavg ~12）：tex_upload 平均 7.1〜7.5ms が最大の zone で logic の大半を占める。CPU では RGBA→ColorImage 変換と memmove が約 45%（perf record）。logic 周期は instrument あり ~31.6Hz・なし ~32.4Hz で Tracy のオーバーヘッドは約 2%（誤差範囲）。perf events は kernel.perf_event_paranoid=1（2026-12-26 に設定）で使えるようになったが、永続化の設定ファイルはないため再起動で既定値に戻る。
- 開発用ツール `tools/host-present-probe/` を追加：ホスト Wayland コンポジタ（GNOME Mutter）における commit→present 遅延を `wp_presentation` で測定するプローブ。`cargo run -p host-present-probe --release` で実行できる。実測では平均約50ms（3フレームの固定パイプライン）。DRM vblank ロガー `vbl_logger.c` も同梱。
- ホストプローブを tvjp-debug パッケージに同梱：`scripts/build-deb.sh` が `host-present-probe` をビルドして tvjp-debug deb に `/usr/bin/tvjp-host-present-probe` として入れるようにした。コンパイル済みバイナリを含むため tvjp-debug の Architecture は all から amd64 に変わった（ファイル名も `tvjp-debug_X.Y.Z-1_all.deb` から `tvjp-debug_X.Y.Z-1_amd64.deb` に変更）。メインの tvjp deb の内容は不変。
- Embedded Wayland Server に linux-dmabuf (zwp_linux_dmabuf_v1 v4) を実装 (Phase B)。Chrome は GPU バッファ (ARGB8888/XRGB8888 × LINEAR / I915 X-tiled / INVALID) を使い、サーバーは surfaceless EGL 経由で EGLImage として import し FBO から glReadPixels で CPU の RGBA に戻す (libEGL/libGLESv2 は libloading で開くためリンク時依存なし。wl_shm 経路は残し、dmabuf 非対応・import 失敗時は shm にフォールバック)。NV12 は広告しない。フレーム遅れプローブの判定閾値を平均 > 16.7ms または p95 > 33.4ms に厳しくした (1 フレーム分の遅れを遅れと判定)。測定結果 (6 回 × 20 秒): before (shm) 平均 7.2/7.3/22.2/7.4/23.2/23.3ms (二峰性)、after (dmabuf) 平均 27.3/27.4/27.2/26.6/27.0/26.9ms、p95 31.5〜32.6ms、表示 fps 56.5〜56.9 — 遅れは改善せず全ランが高遅れモード (~1.55 フレーム) に固定された。主因はバッファ輸送ではなく GUI の描画周期 (~25ms) とみられ、遅れ自体の改善は別課題。dmabuf の効果は shm コピー経路の削減と遅れの安定化。プローブで dmabuf_frames ~1360/20s、shm 0、import 失敗 0 を確認。
- dmabuf パススルー：Chrome の dmabuf GPU バッファを CPU の RGBA に読み戻すのをやめ、記述子としてホストの wl_subsurface に転送するようにした（新規 `src/wayland_host.rs`：ホストの zwp_linux_dmabuf_v1・wl_subcompositor・wp_viewporter にクライアントとして接続し、tvjp ウィンドウのサブサーフェスとして配置。Embedded Wayland Server 側はコンポジットも CPU コピーもしない。web タイルの egui テクスチャアップロードなし）。旧来の EGL 読み戻しパスは残す：`TVJP_DMABUF_PASSTHROUGH=0`、ホストが linux-dmabuf v4 を出さない場合（GNOME Mutter は v4、weston X11 バックエンドは v3 のみ → テクスチャにフォールバック）、present 失敗時。フォールバックとプローブ用に記述子の遅延読み戻し（`latest_frame()`）も残す。wl_shm クライアントは dmabuf がないため従来通りテクスチャ。1seg タイルは従来通り egui テクスチャ（web タイルのみパススルー）。サブサーフェスには空の input region を設定し、クリック／ホバーを親（egui）に通す。プローブ測定（6 回 × 20 秒、低負荷）：before（旧・読み戻し）平均 24.7/24.3/24.3ms、p95 27.4/26.9/26.6ms、after（パススルー）平均 21.4〜21.8ms、p95 23.8〜24.5ms、表示 fps 57.1 — 約 3ms 改善。ただし全ランが厳しい閾値（平均 > 16.7ms）では LAG PRESENT のままで、残る ~21ms は GUI の描画周期・パイプライン遅延でバッファ輸送ではない。GUI 確認（nested weston＋cage、v4）：パススルーで動画が正しいサイズ・位置に表示され、F11 フルスクリーン切替でサブサーフェスも追従。クリックはパススルー経由では未検証（cage を weston 内で動かす環境ではポインタ入力がクライアントに届かず、フォールバックでも UI のクリックが効かないため。weston 直結のフォールバックではクリック動作を確認。空 input region の終端確認は実デスクトップで要確認）。実デスクトップでの確認は未実施。
- ChromeDriver ダウンロードのチェックサム検証（opt-in、3-2）: `TVJP_VERIFY_CHROMEDRIVER=1` で、ダウンロードした zip のサイズと MD5 を Google Cloud Storage のオブジェクトメタデータと照合し、zip の SHA-256 もログに記録する。不一致ならダウンロードを削除してエラーにする。既定は off（既存動作は不変）。なお Chrome for Testing は SHA-256 を公開していないため（2026-12-26 実測）、SHA-256 自体との照合はできない。あわせて clippy の `never_loop`（player/src/lib.rs:509）を解消。
- チャンネル名に「SPORT」を含むものはスポーツ扱いにする（例：ABEMA「MOTOR SPORT」。従来は「SPORTS」のみ）。
- Embedded Wayland Server の入力対応：(a) カーソル形状 — Chrome が要求するカーソル形状（cursor-shape-v1 / wp_cursor_shape_manager_v1）をホスト側ウィンドウのカーソルに反映（入力欄では I ビーム）。(b) コピペ — wl_data_device のクリップボード橋渡しを実装（Chrome の選択範囲をホストへ、ホストのクリップボードを Chrome へ）。(c) IME — text-input-v3（zwp_text_input_manager_v3）をサーバー側で実装し、ホスト IME（IBus/Mozc）の preedit / commit / delete-surrounding を Chrome へ橋渡し。テスト用 HTML `tests/input_probe.html`（副作用のない input / textarea）を追加し、プローブテストで全項目を確認。
- IME の変換候補ウィンドウの位置：Chrome は text-input-v3 の set_cursor_rectangle を送ってこない（WAYLAND_DEBUG で確認。compositor の done 応答ありでも送らない）ため、サーバー側の rect は (0,0,0,0) のままで候補ウィンドウがタイル左上に出ていた。text-input-v3 の commit に対する done 応答をサーバー側で送るようにし（プロトコル上必須の ack）、それでも送られないため JS でキャレット位置を測るフォールバックを追加（CARET_RECT_JS：input/textarea は canvas によるテキスト幅測定、contenteditable は selection の rect）。GUI は Chrome の rect があればそれを、なければ JS の rect をホスト IME に渡す（250ms 間隔でポーリング）。
- IME の変換候補ウィンドウの位置（変換中のズレ）：変換中はキャレットが preedit の末尾にあるため、JS で測る rect は変換範囲の右端を指し、候補ウィンドウが preedit の幅だけ右にズレていた。compositionstart で preedit 開始位置（変換範囲の左端）を記録し、変換中はその位置をホスト IME に渡すようにした（compositionend で通常のキャレット測定に戻る）。プローブで変換中の rect が変換範囲の左端（x ~204）であることを確認。
- IME の変換候補ウィンドウの位置（半分確定後のズレ）：変換候補を半分確定した後、候補ウィンドウが新しい変換範囲の位置に動かないことがあった。JS は compositionstart で記録した開始位置だけを使っていたため、composition が継続して preedit が短くなると開始位置が古いままになる。compositionupdate で現在の preedit を記録し、読み取り時にキャレット位置から現在の preedit 長を引いて開始位置を再計算するようにした（composition が再開する場合は従来通り compositionstart の記録も使う）。また GUI のキャレット位置ポーリングが 250ms 間隔で IME イベント直後の更新が遅れたため、IME イベント（preedit/commit/削除）を受け取ったら即座に再ポーリングし、間隔を 100ms に短縮した。プローブで半分確定の4通りの送り方（分割・単一バッチ・変換あり・delete_surrounding あり）すべてで rect が新しい変換範囲の開始位置に移動することを確認。なお Chrome はいずれの場合も compositionend＋新しい compositionstart を発火する（プローブで確認）ため、JS の開始位置は再開時にも正しく記録される。
- IME の変換候補ウィンドウの位置（半分確定後のズレ、実デスクトップでの再発）：実デスクトップでは半分確定後に候補ウィンドウが残りの変換範囲の左側へ動かないとの報告があった。プローブでは4通りの送り方がすべて通るため、実機の流れとの違いに備えて3点を直した。(a) JS は `input` イベント（insertCompositionText）の preedit も記録するようにし、compositionupdate が来ない場合でも新しい変換範囲の開始位置を導けるようにした。(b) compositionstart が preedit を data に持つ場合はキャレット位置から preedit 長を引いて開始位置を決めるようにした。(c) ホスト IME への commit 転送と同フレームで、Rust 側が確定分の幅だけ開始位置を前進させて予測した rect を渡すようにした（JS の再ポーリングによる確認は ~100ms 後で、候補ウィンドウの位置決めに間に合わない可能性があるため）。また IME 診断ログを追加した（`~/.local/share/tvjp/ime.log`、内容はイベント種別・長さ・位置のみで入力テキストそのものは出さない。`TVJP_IME_LOG=0` で無効化）。プローブに合成イベントでの検証（compositionupdate なし・start に data あり・JS イベントログの排出）を追加。実デスクトップでの再確認はこれから。
- IME の変換候補ウィンドウの位置（半分確定後のズレ、fcitx5 での再発）：実デスクトップ（fcitx5 + hazkey）では半分確定後も候補ウィンドウが残りの変換範囲の左側へ動かないとの報告があった。実デスクトップの IME 診断ログで2つの原因を確認。(a) fcitx5 は commit の直前に空の preedit を送るため、Rust 側が追跡中の preedit 長を消してしまい、commit 時の開始位置予測（predict）が一度も実行されていなかった。空の preedit では直前の長さを保持するようにした。(b) JS の開始位置再計算（キャレット位置 − preedit 長）はキャレットが preedit の末尾にある前提だったが、fcitx5 の半分確定後の流れではキャレットは残り preedit の開始位置にあるため、preedit 幅1つ分だけ左にズレた位置を返していた。値と selection から preedit の開始位置を直接求めるようにし（開始位置・末尾の両方に対応）、変換範囲の右端も別途報告するようにした。プローブに fcitx5 のイベント列（空 preedit → commit → preedit(2) → preedit(1)、カーソル (0,0)）と、キャレットが preedit 開始位置にある合成ケースを追加し、半分確定後の rect が残りの変換範囲の開始位置（x ~124）になることを確認。実デスクトップでの再確認はこれから。
- IME の変換候補ウィンドウの位置（半分確定後のちらつき・Chrome の不安定さ）：実デスクトップでは位置は良くなったが「入力欄が不安定」「Chrome 自体が少し不安定」「ちらつき・JS の遅延のような感覚」との報告があった。IME 診断ログで確認したところ、commit 後の rect ドリフト（406→390→358→278）はユーザーが確定した文字を Backspace で消していたもので、rect がキャレットを正しく追従していただけだった（Backspace は insertCompositionText ではないため JS ログに残らない）。本当の原因は別にあった。(a) commit 時の予測と JS ポーリングの競合：予測が rect を確定後の位置（406）へ動かした直後に、commit が Chrome に届く前（実測 ~190ms）に実行されたポーリングが確定前の位置（326）を返して予測を上書きし、次のポーリングで 406 に戻る（406→326→406 のジャンプ）。予測直後は古い開始位置を示すポーリング結果を無視するホールド（1秒で期限切れ）を追加し、最初の確定後の結果で解除するようにした。(b) 変換中でないときも 100ms 間隔で CARET_RECT_JS をポーリングし続けていたため、WebDriver 経由の eval が Chrome のメインスレッドを占有し、rect の offer が fcitx5 に空 preedit を繰り返し送らせていた。変換中は 100ms、変換中でないときは 500ms にし、空 preedit では即座の再ポーリングをしないようにした（commit の直前の空 preedit は commit 自身が再ポーリングする）。(c) JS の計測コスト削減：canvas を1つだけ生成して使い回し、1回の eval で getComputedStyle / getBoundingClientRect を1回だけにし、不要なキャレット測定をやめた（プローブ実測：JS 自己時間 0.19ms→0.037ms、eval ラウンドトリップ 3.99ms→3.71ms）。プローブに commit 後の Backspace による rect 追従の検証と eval コストの計測を追加。実デスクトップでの再確認はこれから。
- FFI の安全性向上（2-4）：セッション（`TvjpSession`）とプレイヤー（`TvPlayer`）の C ハンドルを Arc-in-raw-pointer 化した（グローバルレジストリなし）。各 FFI 呼び出しは一時的に Arc を再構成して clone を保持するため、実行中の呼び出しがある間の `stop` による解放（二重解放・use-after-stop の競合）をなくした。`tvjp_play_stop` に `catch_unwind` を追加し、close は冪等にした。Python `Session` に `threading.RLock` を追加して全メソッドを直列化し、`stop()` の二重呼び出しを no-op にした。プレイヤーの公開 FFI 関数を `unsafe extern "C" fn` にし、clippy の `not_unsafe_ptr_arg_deref`（2件）を解消した。テスト追加：FFI 二重解放・並行操作の単体テスト（`ffi.rs` / `player/src/lib.rs`）、`check_api.py --play` の並行 state 呼び出し＋二重 stop チェック。なお生ポインタでの二重 `stop` は設計上未定義動作のまま（free と同じ）で、Python ラッパーと呼び出し側（`Player::stop` の handle take）で防止する。`play_switch` の「切替中の state は session is closed を返す」挙動は変えていない。
- Chrome の起動引数に `--disable-features=HardwareMediaKeyHandling` を追加（`src/chrome.rs` の `create_session`）。Chrome 自身が MPRIS プレイヤー（`org.mpris.MediaPlayer2.chrome.*`）を登録して tvjp の MPRIS（`org.mpris.MediaPlayer2.tvjp`）とメディアキー操作盤が二重に表示されるのを消すため。実デスクトップでの二重表示の消失は未確認。


## 0.7.2 (2026-12-25)

- 英語版 README（0.7.1 の内容に加えて README を英語化）。python/README.md は英語が手前・日本語が後の構成にし、ルート README は日本語を主として英語版を README.en.md として分離。PyPI の long_description が初めて英語から始まる。
- リリース手順のドキュメント化：RELEASE.md を新規作成（バージョンバンプ、タグ打ち、release.yml の流れ、検証、失敗時の復旧）。AGENTS.md / SPEC.md にも役割とリンクを追加。
- pyproject.toml のバージョン同期：`python/pyproject.toml` の version と `python/src/tvjp/__init__.py` の `__version__` をリリース版に合わせ、`.dev0` を廃止。
- release.yml のコメント修正：ヘッダーコメントを実際の挙動に合わせた（PyPI 公開はタグ push のときだけ。動作自体は変更なし）。
- ドキュメントのバージョン記述の更新：README.md / README.en.md の deb ファイル名、python/README.md のバージョン記述、AGENTS.md / SPEC.md の現状バージョンの記述を 0.7.2 に合わせた。

## 0.7.1 (2026-12-25)

- README 更新のみのリリース（コード変更なし）。GitHub リリース 0.7.0 と PyPI 0.7.0 の公開後に行ったドキュメント更新をまとめたもの。
- pip インストール情報の更新：`pip install tvjp`（PyPI 公開の manylinux wheel、Python 3.9+、コンパイル不要）を主軸にし、古い開発版の記述（`0.7.0.dev0` のファイル名、リポジトリからの wheel ビルド手順）を削除。
- インストール節の並べ替え：deb パッケージ（GUI アプリ本体・推奨）→ pip（Python API）→ ソースからビルド＆インストール（`make install`）。
- python README への tvjp の説明の追加：tvjp が何か（ワンセグ放送とインターネット TV・ライブ配信を同じ画面で見るアプリ）、このパッケージが tvjp の Python API であること。`python/src/tvjp/__init__.py` の docstring も更新し、古い「開発版スナップショット」の記述を削除。

## 0.7.0 (2026-12-24)

- バージョン 0.7.0（deb リビジョンは新しい上流バージョンのため -1）。GitHub リリースはまだ作成していない（2026-12-24 時点）。
- このバージョンに含まれる主な変更：停止ボタンのステータスバー移動と■/▶トグル化（Web対応）、メディアキー対応（MPRIS）、次/前チャンネル API（FFI 26関数）、ステータスバーの音量調節 UI（プレイヤー側の音量）、F11 全画面（UIも隠す）、ライブ1seg→Web切り替えのクラッシュ修正、ドキュメントの記号の絵文字化、ステータスバーの整理（読み込み中 ⏳ 表示・|◀◀/▶▶|・⛶・スピーカーボタン・ツールチップ）、Python API の拡充（13→24関数）、DRM軽量化テストの TVer 修正、`libtv_player.so` から `libtvjp_oneseg.so` へのリネーム、pip wheel（0.7.0.dev0）。詳細は下記の各節を参照。
- deb には共有ライブラリ `libtvjp.so` と1segプレイヤー `libtvjp_oneseg.so` を同梱する。chromedriver は同梱しない（バージョン照合＋ダウンロードフォールバックの仕組みのまま）。
- インストール：`sudo dpkg -i ~/tvjp/deb/tvjp_0.7.0-1_amd64.deb ~/tvjp/deb/tvjp-debug_0.7.0-1_all.deb`（実インストールと実ユーザーでの確認は実機での作業が必要）。

## ライブ1seg→Web切り替えのクラッシュ修正 (バッチ3項目1、2026-12-24)

- 2026-12-24 ~20:22 JST の指示の項目1を実装した。ライブ1seg再生中に Web チャンネルへ切り替えるとプロセスが無言で終了することがあった (バッチ2検証で5回中3回)。直前のログは必ず `player: event forwarder did not exit in 2s, detaching` だった。
- 原因 (2つが重なったもの): (1) 1segプレイヤー (`libtvjp_oneseg.so`) のイベント・フォワーダ・スレッドは、GUI の32スロットのイベントチャンネルへ制御イベント (StreamInfo / ServiceInfo / Finished / Error) をブロッキング送信していた。GUI は `Player::stop()` の最中はチャンネルを排出しないため、チャンネルが満杯のときにフォワーダが2秒の終了待ちに間に合わずデタッチされていた。(2) デタッチされても `tv_player_stop` は `ctx` を返しており、呼び出し側 (`Player::stop`) がそれを解放していたため、まだコールバック内で `ctx` を使っているフォワーダ・スレッドに対する use-after-free になっていた。解放後にフォワーダの送信がほどけたタイミングでヒープが再利用されていればクラッシュし、されていなければ何も起きないため、発生が確率的だった (3/5)。
- 修正 (最小限。1seg再生そのものの挙動は変えていない): (a) `src/player_lib.rs` — 4つのコールバック (StreamInfo / ServiceInfo / Finished / Error) の送信を `send` から `try_send` に変更 (VideoFrame と同じく、満杯時は捨てる。停止時に捨てられても GUI は当該プレイヤーを破棄する最中であり、ServiceInfo は次の SDT/EIT で更新される)。(b) `player/src/lib.rs` — `tv_player_stop_inner` でフォワーダのどちらかが2秒で終了しなかった場合、`ctx` を返さず null を返す (デコード・スレッドのデタッチ時と同じ規則)。呼び出し側は null の `ctx` をリークする (既存の扱い)。これにより、フォワーダが止まる理由が何であれ、生きているスレッドの下で `ctx` が解放されることはなくなった。`src/player.rs` のコメントも合わせて更新した。
- 再現の試み (未修正ビルド b82b838): MPRIS 経由の1seg→Web→1seg切り替えを3キャンペーン計72回 (通常、遅延0/2/6秒、CPU全負荷時を含む) 行ったが、クラッシュもフォワーダ警告も一度も出ず、元の3/5はこの環境・手順では再現しなかった。代わりに停止の仕組みを切り出した回帰テスト (`tests/stop_stall_probe.rs`) で確実に再現した: 録画TSを誰も排出しない32スロットのチャンネルで再生し、デコーダが走り切ってから `stop()` すると、修正前は `stop took 2.001791789s` (フォワーダの2秒デタッチ待ち) でテストが失敗し、修正後は `stop took 594.467µs` で成功する。このテストは `#[ignore]` 付きで残した (録画TSフィクスチャが必要なため。フィクスチャが無い環境ではスキップして成功する)。実行: `cargo test --release --test stop_stall_probe -- --ignored --nocapture`。
- 検証: `cargo build --workspace --release` (default / `--features wayland` / `--no-default-features`) いずれも成功。`cargo test --workspace --release` は 92 passed (tvjp) + 2 passed (tv-player) (default / wayland)、88 passed + 2 passed (--no-default-features)、0 failed (警告は既存の2件のみで、今回の変更ファイルには無い)。GUI (ネストした weston、Embedded Wayland Server 経路、wayland 有効ビルド、MPRIS の Next/Previous で切り替え) で修正ビルドを確認した: 1seg→Web→1seg を12ラウンド24回すべて成功し、終了コード 0 (MPRIS Quit) で、`event forwarder did not exit` の警告は0回。1seg→1seg も確認した (ch27→ch26 NHK E ロック→ch27 NHK G ロック)。録画 ch27 TS のヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京) で PASS (`/tmp/ch27_1seg.ts`)。Web はヘッドレス API で ABEMA NEWS と TVer 日テレ系の再生・一時停止・再開・ミュート・音量・次/前チャンネルを確認 (`python/check_api.py --play`、ALL CHECKS PASSED)。GUI での Web 再生は別 HOME (Chrome プロファイル分離) のインスタンスで TVer 日テレ系を確認した (タイルに表示、Embedded Wayland Server clients=2、toplevel_mapped、frame_serial 1017→1501)。なお検証中に、並行中の他ワーカーの tvjp インスタンスが起動した後 (21:26頃) はこちらの Chrome セッション作成が `SingletonLock` の競合で失敗した (共有プロファイル `~/.cache/tv-viewer/chrome` を2インスタンスで使う既存の制限で、今回の修正とは無関係。新しいプロファイルでは Chrome は正常に起動することを確認済み)。そのため GUI 切り替えキャンペーンの12ラウンド目の Web 起動は1回失敗したが、tvjp 自体は生き残り、後続の Web→1seg も成功した。
- GitHub リリースは作成していない。deb はリビルドしていない。

## ステータスバーの整理: 読み込み中表示・|◀◀/▶▶|・⛶・スピーカーボタン・ツールチップ (バッチ3 項目3〜8、2026-12-24)

- 2026-12-24 ~20:22 JST の指示の項目3〜8を実装した。ステータスバーを一列に整理し、左端に |◀◀・[■/▶]・▶▶|・⛶、中央にサービス名・番組名・ストリーム情報・状態表示、右端にスピーカーボタン＋音量スライダーを置いた。音量の数値表示とショートカット表示はステータスバーから無くし、ツールチップへ移した。
- 項目3 (読み込み中表示): [■/▶]トグルは読み込み中に ⏳ を表示する (文字化けせず描画できることをスクリーンショットで確認した。Kimura提案の 🞉 ではなく ⏳ を選んだ)。Webはチャンネル選択から video の再生確認まで、1segは受信開始から最初のフレーム表示まで読み込み中にする。停止・エラー・EOFで解除する。Webは `video_state_async` で1秒間隔・最大60回までポーリングし、60回超えたら警告ログを出して解除する (ログインページ等で読み込み表示が残り続けるのを避けるため)。FFI/Python の動画状態に `loading` を追加した (`VIDEO_STATE_JS` / `VIDEO_RESUME_JS` / `VIDEO_VOLUME_JS` の3形状すべて。定義: video要素なし、または一時停止中で currentTime==0 かつ readyState<3 のとき true。再生中・再生済み・準備完了の一時停止では false)。デバッグ状態ファイルにも `loading` を追加した。読み込み中の定義は SPEC.md の「読み込み中表示」の節に記録した。
- 項目5 (|◀◀・▶▶|): [■/▶]の左に|◀◀、右に▶▶|を置き、`play_prev_channel` / `play_next_channel` を呼ぶ (MPRIS・APIと同じ内部処理。現在のジャンル内で順に移動し、末尾で折り返す)。
- 項目6 (⛶): ▶▶|の右に少し空白を空けて⛶ボタンを置き、`toggle_fullscreen` を呼ぶ (クリックで全画面化、再度クリックまたはF11で復帰)。上部パネルの「全画面 (F11)」ボタンは除去し⛶に一本化した。全画面中はステータスバー自体が隠れるため、終了はF11と「全画面表示中 — F11で終了」のヒントで行う (現状のまま)。
- 項目7 (スピーカーボタン): 「音量:」テキストをやめ、ミュート状態で表示が変わるスピーカーボタンにした (🔊/🔇)。クリックでミュートを切り替える。スライダーは残した (数値表示なし)。
- 項目8 (ツールチップ): 音量の数値 (0–100%) とショートカット表示 (例: 「F11: 全画面」) をツールチップへ移した。スピーカーのツールチップは「クリックでミュート (音量 N%)」、⛶は「全画面 (F11)」、|◀◀/▶▶|は「前のチャンネル」/「次のチャンネル」、■/▶は「停止」/「再生」(読み込み中は「読み込み中… — クリックで停止」)。ステータスバーに数字・ショートカットの直書きは無い。
- 検証: `cargo test --workspace --release` は 92 passed (tvjp) + 2 passed (tv-player)、0 failed (default / wayland)、88 passed + 2 passed (--no-default-features)。録画 ch27 TS のヘッドレス復号は 424 フレームで PASS。`check_api.py` は 49 PASS (TVJP_LIB_PATH=target/release/libtvjp.so。`video()` の `loading` が再生中に false になること、pause 後も false であること、next/prev の往復を含む)。DRM軽量化テスト `chrome_drm_services` は PASS (92.11秒、TVer/ABEMA NEWS/Twitch で playing、NHK ONE G/E は EME のみ)。GUI は Wayland 側 (ネストした weston、Embedded Wayland Server 経路、Xvfb :98 上の weston `--socket=wayland-b3sb`) で確認した。Web: TVer 日テレ系の選択直後に ⏳ が表示され (デバッグ状態 `loading=true`)、再生開始で ■ に戻る (`loading=false`)。|◀◀/▶▶| のクリックで日テレ系⇔テレ朝系が切り替わる。⛶ のクリックで `fullscreen=true` (タイル 1280x720)、F11 で復帰。スピーカーボタンのクリックで `muted` が true/false に切り替わり、スライダーのゆっくりしたドラッグで `volume` が 1.0→0.25 に変わり `channels.toml` に保存される (速いドラッグや単発クリックでは変わらない。項目5の検証と同じ egui の挙動)。ツールチップはスピーカー「クリックでミュート (音量 25%)」、⛶「全画面 (F11)」、■「停止」のホバー表示を確認した。1seg: ch27 の選択直後に ⏳ が表示され、初フレーム表示で ■ に戻る (`loading` true→false、`locked=true`)。|◀◀/▶▶| で ch27⇔ch26 (NHK E) が切り替わり、▶▶| では ch27→tver-ntv (総合内の次のチャンネル) へも切り替わる。⛶ で `fullscreen=true`、F11 で復帰 (再生継続)。スピーカーボタンで `muted` 切替、スライダーで `volume` 0.25→0.62 に変化し保存されること、■ のツールチップ「停止」を確認した。X11 フォールバック (Xvfb :98、WAYLAND_DISPLAY なし) でも 1seg ch27 が再生し (表示 819 フレーム)、ステータスバーに ■ が表示されることを確認した (起動時に既定で ch27 が始まる既存の挙動)。
- 検証中の観察: Web ABEMA NEWS の GUI 再生で、ドライブ完了 (`played=true`、`soundOn=true`、`fullscreen=true`、デバッグ状態 `loading=false`) の後に映像が静止画のままになることがあった。タイル中央の ▶ をクリックすると再生が始まった (6秒後の比較でタイルの変化ピクセル 311,211、frame_serial 3045→3450)。`drive_player`・ナビゲーションは本項目で触っておらず、ヘッドレスの check_api.py では同チャンネルが再生確認済みのため、ABEMA ページ側の条件と思われるが断定していない (項目3〜8の回帰ではない)。TVer 日テレ系では同経路でライブ再生を確認した。
- 検証中に既存の問題に当たった: ライブ 1seg 再生中に Web チャンネルへ切り替えると、プロセスが無言で終了することがある (既知、5 回中 3 回。直前のログは必ず `player: event forwarder did not exit in 2s, detaching`)。今回は Web→1seg、1seg→Web (▶▶| で ch27→tver-ntv)、Web→1seg (|◀◀ で tver-ntv→ch27) の切り替えはいずれも成功した。クラッシュ修正は別ワーカーの担当。
- GitHub リリースは作成していない。deb はリビルドしていない。

## ドキュメントの記号を絵文字に (バッチ3項目2、2026-12-24)

- 2026-12-24 ~20:22 JST の指示の項目2を実装した。ドキュメント (README.md / SPEC.md / CHANGELOG.md) 中の停止・再生・次・前の記号を読みやすい絵文字に置き換えた: 停止→⏹、再生→▶️、次→⏭、前→⏮。対応表は `SPEC.md` の「メディアキー (MPRIS)」に記録した。今後のドキュメントはこの絵文字を使うこと。
- 置き換えたのはメディアキーや操作を指す記述のみ。GUI のボタン表示そのものを指す記述は画面表示と一致させるため旧記号のまま残した。コード中の記号 (`src/app.rs` のボタンラベルなど) は変更していない。
- GitHub リリースは作成していない。deb はリビルドしていない。コードの変更なし。

## アプリ全体の全画面表示 (F11キー、項目6、2026-12-24)

- 2026-12-24 の指示の項目6を実装した。F11キーでアプリ全体を全画面にし、チャンネル一覧とステータスバーを隠して映像だけを表示する。もう一度F11で元に戻る。
- 変更範囲: `src/app.rs` のみ (他ファイルの変更なし)。`ViewerApp` に `fullscreen` / `fullscreen_hint_until` を追加。`logic()` で F11 のキー押下を拾って `toggle_fullscreen()` が `ViewportCommand::Fullscreen` を送る (`winit` の全画面化)。`ui()` は全画面中は上部パネル (チャンネル一覧) と下部パネル (ステータスバー) を描かず、映像エリアがウィンドウいっぱいになる。全画面に入った直後は左上に「全画面表示中 — F11で終了」を約3秒表示する。ウィンドウ表示中は上部パネルに「全画面 (F11)」ボタン、ステータスバーに `F11: 全画面` の表示がある。デバッグ状態ファイル (`TVJP_DEBUG_STATE`) に `fullscreen` を追加した。
- Chrome の F11 との衝突回避: アプリの F11 を優先する。Web タイルから Chrome へのキー転送 (`forward_web_input_wayland`) では F11 を送らない (`key_forwarded_to_chrome`、単体テスト付き)。転送すれば Embedded Wayland Server 内で Chrome の toplevel 全画面も同時に切り替わり、2 系統が食い違うため。CEF 経路はもともと F11 を転送しない (`key_vk` に F11 の対応が無い)。埋め込みサーバのプローブ (`probe_chrome_f11_toggle`) はサーバへ直接 F11 を送るため影響を受けない。全画面中もマウス・キーボードはそのまま使え、タイルが広がった分だけ `follow_chrome` が Chrome のサーフェスを大きくする。X11 フォールバックでも同じ `ViewportCommand::Fullscreen` が使われる。Python API に全画面は無い (ヘッドレスでは表示が無いため無意味)。
- 検証: `cargo build --workspace --release` (default / `--features wayland` / `--no-default-features`) いずれも成功。`cargo test --workspace --release` は 92 passed (tvjp) + 2 passed (tv-player) (default / wayland)、88 passed + 2 passed (--no-default-features)、0 failed。GUI (ネストした weston、Embedded Wayland Server 経路、wayland 有効ビルド) で 1seg ライブ ch27 と Web ABEMA SPECIAL の両方で F11 全画面・復帰を確認した。1seg: F11 で `fullscreen=true`、映像が 1280x720 いっぱいに広がりパネルが消え、ヒント「全画面表示中 — F11で終了」表示、再度 F11 で復帰し再生継続。Web: タイル 960x422 → F11 で 1280x720 (`embedded_wayland` target==configured==frame==1280x720、Chrome 自身の toplevel 全画面は切り替わっていない)、マウス移動可、再度 F11 で 960x422 に復帰し再生継続。X11 フォールバック (Xvfb :11、WAYLAND_DISPLAY なし) でも 1seg ch27 で「全画面 (F11)」ボタンによる全画面化と F11 キーによる復帰を確認した (裸の Xvfb では WM が無いため `xdotool key F11` だけではフォーカスが届かず、`windowfocus` 指定が必要だった。テスト手順の問題でアプリの問題ではない)。main ed046cc へ rebase 済み (競合は `src/app.rs` の `logic()` のみ。MPRIS 起動ブロックと F11 トグルの両方を残した)。
- 検証中に既存の問題に当たった: ライブ 1seg 再生中に Web チャンネルへ切り替えると、プロセスが無言で終了することがある (5 回中 3 回)。直前のログは必ず `player: event forwarder did not exit in 2s, detaching` で、成功した切り替え (2 回) ではこの警告は出ない。■ 停止 (ライブ 1seg) と、停止後の Web 開始は問題なく動く。項目6のコード (F11/全画面) は切り替え経路に触れておらず、F11 を押さない切り替えでも再現するため、項目6の回帰ではない。1seg プレイヤー (`libtvjp_oneseg.so`) の停止時のフォワーダ・スレッド周りの既存の競合と思われる。回避策は ■ で止めてから Web を開くこと。終了コードは未取得 (計測付きの再実行では再現しなかった)。
- GitHub リリースは作成していない。deb はリビルドしていない。

## ステータスバーに音量調節 UI を追加 (n5、2026-12-24)

- 2026-12-24 ~16:22 JST の指示の項目5を実装した。画面下部のステータスバーに音量調節を追加した: スライダー 0–100% と「ミュート」トグルで、再生中のソース (ワンセグ / Web) の音量を変えられる。項目1の■/▶トグルと同じステータスバーにあり、競合なく共存する。
- 方式はプレイヤー側の音量で、PipeWire のアプリ別音量 (wpctl / pw-cli) は不採用。ワンセグの音は tvjp 自身の cpal 出力なので `src/audio.rs` に `VolumeGain` (共有の AtomicU32/AtomicBool) を追加し、コールバックが呼び出しごとに1回だけゲインを読んでサンプルに掛ける (ミュート時は 0.0)。Web の音はページのメイン `<video>` の `volume` / `muted` で、FFI の `tvjp_play_volume` / `tvjp_play_mute` と同じ手口 (100x100px 超で最大の video)。`src/chrome.rs` に `ChromeBackend::set_video_volume` (同期) と `set_video_volume_async` (GUI 用) を追加した。GUI (`src/app.rs`) はチャンネル開始時とスライダー/ミュート変更時に dirty フラグを立て、`poll_web_volume` が 1 秒間隔・最大 20 回まで再試行する (video 未マウント時と、プレイヤー駆動が `play()` 解決の約 500ms 後に一度 unmute することへの対処)。設定は `channels.toml` の `volume` (0.0–1.0、既定 1.0) / `muted` (既定 false) に保存され (`Config::save_volume`、行単位の書換え、正規表現なし)、書き戻しはドラッグ終了時とミュート切替時に行う。デバッグ状態ファイルに `volume` / `muted` を追加した。CEF / Servo バックエンドには音量の経路が無いため、値は保存されるだけで反映されない。
- 検証: `cargo build --workspace --release` (default / `--features wayland` / `--no-default-features`) いずれも成功。`cargo test --workspace --release` は 87 passed (tvjp) + 2 passed (tv-player)、0 failed、12 ignored。録画 ch27 TS のヘッドレス復号は 424 フレームで PASS。Web 音量の ignored テスト `chrome_video_volume` は Xvfb 経由で PASS (ABEMA NEWS で volume 0.3 → `volume:0.3, muted:false`、mute → `muted:true, volume:0.3`、volume 0.8 → `volume:0.8, muted:false` を読戻し)。GUI は Wayland 側 (ネストした weston、Embedded Wayland Server 経路、Xvfb :98 上の weston `--socket=wayland-n5`) で確認した: 1seg ライブ ch27 がロック (`locked=true`、320x180、14.98fps、NHK G) し、ステータスバーの音量スライダーのドラッグで `volume` が 1.0→0.0→0.7→0.2 と変わり (デバッグ状態ファイルで確認)、「ミュート」トグルで `muted` が変わり、`channels.toml` に `volume = 0.20` / `muted = false` が保存されることを確認した。項目1の■/▶トグルも同じステータスバーで動作すること (■ で `playing=false`、`status="停止しました"`、▶ で再開) を確認した。GUI 操作の注意: egui のスライダーは単発クリックでは値が変わらず、ゆっくりしたドラッグで変わる (速いドラッグや単発クリックは反映されない)。また、ステータスバーの行位置はスクリーンショット解析で特定した (tvjp ウィンドウは weston 出力内で x≈103–1063、y≈0–693 に配置され、音量スライダーは画面座標で x≈149–275、y≈682)。
- 残っている点: 1seg の可聴レベルの A/B 比較 (PipeWire モニタ録音の RMS を volume 1.0 と 0.2 で比較) は未実施。実施しなかった理由: ライブ 1seg の受信が途中で止まった (RTL-SDR ドングルを並行作業中の他ワーカーの rx1seg が保持しており、再受信してもロックしない)。`--play-file` は音声を破棄する仕様 (`play_file_test` が audio チャンネルを読み捨てる) のため音量確認に使えず、GUI の `--file` 再生は実時間ではなく高速に復号するため RMS 比較にも使えない。共有 sink のモニタ録音には他ワーカーの tvjp の音声が混ざることも確認した (無音のはずの 10 秒録音で RMS 1378.9)。volume 1.0 でのライブ 1seg のモニタ録音は RMS 1358.7 (20 秒、実音声あり) で、ゲイン 1.0 での音声経路は確認済み。ゲインの数値計算は単体テストで確認済み。ドングルが空いたタイミングでの再確認が望ましい。
- main e81da68 へ rebase 済み (競合は `src/config.rs` の tests のみ解消)。GitHub リリースは作成していない。deb はリビルドしていない。

## メディアキー対応 (MPRIS) (n2、2026-12-24)

- 2026-12-24 ~16:22 JST の指示の項目2＋項目4をまとめて実装した。キーボードのメディアキー (⏹ ▶️ ⏭ ⏮) や GNOME のメディアコントロール、`playerctl` / `dbus-send` から操作できる。Wayland (GNOME) 環境では X11 のグローバルキーフックが使えないため、MPRIS (D-Bus の `org.mpris.MediaPlayer2`) で受ける。
- 実装 (`src/mpris.rs`、新規。zbus 5、`tokio` feature を `Cargo.toml` に追加): D-Bus 名 `org.mpris.MediaPlayer2.tvjp` で `/org/mpris/MediaPlayer2` に `org.mpris.MediaPlayer2` / `org.mpris.MediaPlayer2.Player` を出す。対応付けは ⏹ (`Stop` / `Pause`) → `stop_playback`、▶️ (`Play`) → `resume_playback`、`PlayPause` → `is_playing` により停止・再開の切替、⏭ (`Next`) → `play_next_channel`、⏮ (`Previous`) → `play_prev_channel`、`Quit` → ビューポートを閉じる (通常の終了と同じ)。停止・再生・チャンネル切替のロジックは複製せず、項目1・項目3の `ViewerApp` メソッドを呼ぶだけである。D-Bus 処理は専用スレッド (独自の tokio current-thread ランタイム) で行い、eframe のメインスレッドをブロックしない。コマンドは `std::sync::mpsc` で GUI へ渡し、`ViewerApp::logic()` の先頭で `handle_mpris_command()` が振り分ける。コマンド到着時は D-Bus スレッドから `request_repaint()` を呼ぶため、GUI がアイドル状態でも次のフレームで処理される。
- 状態の反映: `PlaybackStatus` は再生中 `Playing`、停止中 (再開できるチャンネルを覚えている) `Paused`、何も再生したことがないとき `Stopped`。`Metadata` は `mpris:trackid` (`/org/mpris/MediaPlayer2/tvjp/<1seg|web|file>/<id>`、オブジェクトパスに使えない文字は `_` に置換) と `xesam:title` (`"ch27 NHK G"` のような `id 名前`)。GUI が毎フレーム共有状態へ書き込み、D-Bus スレッドが 200ms ごとに変化を見て `PropertiesChanged` を出す。ライブ放送のため `mpris:length` は出さず、`Position` は 0、`CanSeek` は false、`Seek` / `SetPosition` / `OpenUri` は受けて無視する。`Volume` は常に 1.0 を返し、設定は無視する (音量 UI 自体は項目5で実装済みだが、MPRIS の `Volume` とはまだ結び付いていない。残課題)。セッションバスが無い環境では警告ログを出してメディアキー無しで起動する。
- ドキュメント: `SPEC.md` に「メディアキー (MPRIS)」の節を追加し、停止・再開と次/前チャンネル API の節の「後のメディアキー項目」への言及を現状に合わせた。`README.md` の「使い方」に「メディアキー」を追加した。
- 検証: `cargo build --workspace --release` (default / `--features wayland` / `--no-default-features`) いずれも成功。`cargo test --workspace --release` は 85 passed (tvjp、新規 mpris 4 件を含む) + 2 passed (tv-player)、0 failed、11 ignored。録画 ch27 TS のヘッドレス復号は 424 フレームで PASS。GUI は Wayland 側 (ネストした weston、Embedded Wayland Server 経路、専用の D-Bus セッションバス) で確認した。1seg ライブ ch27: MPRIS Stop で `playing=false`、`shown` が 61 で凍結、`status="停止しました"`、`PlaybackStatus="Paused"`、Play で再受信し `shown` 61→237→327 (約15fps)、`PlaybackStatus="Playing"`。Previous で ch27→ch26 (NHK E)、Next で ch26→ch27 (どちらも再生中・ロック中、`Metadata` も追従)。Web (TVer 日テレ系、Next で ch27 から移動): `played=true`、`soundOn=true`、`fullscreen=true` の再生中に Stop でログ `stop_playback: chrome video paused: {... "paused": true}`、`playing=false`、Play でログ `resume_playback: chrome video resume: {... "paused": false}`、`playing=true`。`PropertiesChanged` シグナルも dbus-monitor で確認した (Stop で `PlaybackStatus="Paused"`、Play で `"Playing"`)。`Quit` で GUI が終了することも確認した。X11 フォールバック (Xvfb :103、録画 TS のファイル再生) でも MPRIS 名の取得と Play/Stop コマンドの到達・処理を確認した。
- 項目5 (音量調節 UI) の main 統合 (ce6ac32) 後に rebase し、再検証した。競合は `CHANGELOG.md` のみ (両項目の追記を両方残した。`src/app.rs` は自動マージされ、MPRIS のフィールド・`logic()` の取り出し・`handle_mpris_command` と項目5の音量処理が共存することを確認した)。`cargo test --workspace --release` は 91 passed (tvjp) + 2 passed (tv-player)、0 failed、12 ignored。録画 ch27 TS のヘッドレス復号は 424 フレームで PASS。GUI (Wayland 側、ネストした weston) で 1seg ライブ ch27 を再確認した: Stop で `playing=false`、`shown` が 988 で凍結、`status="停止しました"`、Play で再受信し `shown` 988→1231、Previous で ch27→ch26、Next で ch26→ch27 (いずれも再生中・ロック中)。`Quit` での終了も確認した。
- 検証中の注意点: `dbus-send` は `--print-reply` を付けないとこの環境ではメッセージがバスに送られず (dbus-monitor で確認)、メディアキーが効かないように見える。`--print-reply` 付き (GNOME や `playerctl` と同じ、応答を待つ呼び出し) ではすべて届く。1seg の初回ロックが遅れたのは並行中の他項目のワーカーが RTL-SDR チューナーを使っていたためで、本項目の問題ではない (チューナーが空いてから再開し、上記の通り確認した)。停止時に GUI スレッドがプレイヤー終了待ちで最大 5 秒ブロックされる既存の挙動があるため、停止直後 (5 秒以内) の状態確認では `playing` がまだ true に見えることがある。
- GitHub リリースは作成していない。deb はリビルドしていない。

## 停止ボタンをステータスバーへ移動し■/▶トグルに (n1、2026-12-24)

- 2026-12-24 ~16:22 JST の指示の項目1を実装した。チャンネル一覧上部にあった「停止」ボタンをステータスバーへ移動し、再生中は■、停止中は▶のトグルにした。停止中は隣に「○ 停止中」を表示する。まだ何も再生していないときは▶は押せない。ワンセグ・Webのどちらにも効く。
- 内部処理 (`src/app.rs`): `ViewerApp::stop_playback()` / `resume_playback()` / `is_playing()` を追加 (後のメディアキー項目がこの名前で呼ぶ)。停止したチャンネルは `last_played` に覚え、再開はそこから行う。Web (selenium-chrome) はメイン `<video>` を `v.pause()` / `v.play()` で止め・再開する (Chrome は開いたまま。`play()` を拒否するプレイヤーではチャンネルを開き直す)。CEF は `about:blank` へ、Servo はウィンドウを閉じ、再開は開き直す。ワンセグ/ファイルは受信・再生を止め、再開は再受信 (ライブ放送のため一時停止はできない)。チャンネル切替・終了時の全停止は従来通り `stop_playback_inner(true)`。メイン `<video>` の選択規則と `VIDEO_STATE_JS` / `VIDEO_RESUME_JS` / `video_action_js` を `src/ffi.rs` から `src/chrome.rs` に移し、`ChromeBackend::pause_video` / `resume_video` / `video_state` として FFI のヘッドレス再生制御と共有した。
- 検証: `cargo build --workspace --release` (default / `--features wayland` / `--no-default-features`) いずれも成功。`cargo test --workspace --release` は 81 passed (tvjp) + 2 passed (tv-player)、0 failed、11 ignored。録画 ch27 TS のヘッドレス復号は 424 フレーム (packets=1108、audio 663) で PASS。GUI (ネストした weston、Embedded Wayland Server 経路、wayland 有効ビルド) で 1seg ライブ ch27 と Web ABEMA NEWS の両方で ■ 停止・▶ 再開を確認した。1seg: ■ で `playing=false`、`shown` が 2872 で凍結、rx1seg 終了、`status="停止しました"`、▶ で再受信し `shown` 2872→3128 (fps 13.2)。Web: ABEMA NEWS がタイル内再生 (`frame_serial` 進行、`played=true`、`soundOn=true`、`fullscreen=true`)、■ でログ `stop_playback: chrome video paused: {... "paused": true}`、`frame_serial` 2399 で凍結、▶ でログ `resume_playback: chrome video resume: {... "paused": false}`、`frame_serial` 2533→2715。X11 フォールバック (Xvfb) でも 1seg ch27 が 14.1fps で再生し、ステータスバーの■が表示されることを確認した。検証中に旧ビルド (wayland 無効) で Chrome が別ウィンドウになり tvjp が覆われて SIGTERM が効かなくなる既存の問題に当たった (Embedded Wayland Server 経路では起きない)。また、Web 再生中にステータスバー左のサービス名が直前の 1seg のもの (NHK携帯G・東京) のままになる既存の表示の癖がある (右側の状態表示は Web のものに変わる)。いずれも今回の範囲外のため修正していない。
- main 15c3c45 へ rebase 済み (競合は `src/chrome.rs` のみ。DRM 修正の `click_selector` と本項目の `pause_video` / `resume_video` / `video_state` の両方を残した)。GitHub リリースは作成していない。deb はリビルドしていない。

## DRM 軽量化テストの TVer 失敗の修正 (2026-12-24)

- 2026-12-19 の指示の項目2 (次バッチの2) を 2026-12-24 に実装した。DRM 軽量化テストで TVer の VOD エピソード (https://tver.jp/episodes/ep9niwjqiy) が 150 秒以内に再生開始しなかった失敗を修正した。項目3の回帰ではない (無変更の 92334c2 でも再現済み)。
- 原因: Windows UA ではエピソードページにメインの video.js プレイヤーと、動画全体を覆う大きな再生ボタン `#episode-play` が出る。`video.play()` を先に呼ぶと promise は解決するが動画は直後に再停止し、しかも `#episode-play` が消えるため以後再生できなくなる。`click_video` は `#episode-play` に intercept される。`#episode-play` の実クリックが再生の鍵で、その後で開く年齢アンケート (生年月日・性別・郵便番号) に回答すると再生が始まる。
- 修正は `src/chrome.rs` のみ。テスト側 (`poll_main_video`): TVer では `#episode-play` の出現を最大30秒待って実クリックし (新規 `ClickSelector` 経路)、年齢アンケートを回答し (ABEMA と同じ方式のダミー成人プロフィール)、ミュート `play()` を上限なしでポーリングする。実使用側 (`drive_player`): 再生ラウンド後の遅延モーダル処理で TVer のアンケートに回答する (ABEMA と同じ形)。他のサービス (ABEMA、NHK ONE、Twitch、YouTube Live など) には触れない汎用的な方法で、TVer 以外では各ステップは no-op になる。
- 検証: DRM 軽量化テスト (代表5ch) が Wayland 側 (ネストした weston、Embedded Wayland Server 経路) で PASS (132.65 秒)。TVer / ABEMA NEWS / Twitch が `playing: true`、NHK ONE G/E は EME 解決。X11 フォールバック (一時的な Xvfb) でも PASS (120.06 秒)。`drive_player` の実使用経路も一時的な統合テストで確認 (ep9niwjqiy と第2エピソード epwohh81rt の両方で再生開始、アンケートモーダルは閉じる、全画面化も確認。コミットには含めない)。GUI (ネストした weston、修正ビルド) では TVer ライブと ABEMA NEWS が再生中 (`playing: true`、`soundOn=true`、`fullscreen=true`)。単体テストは 72 passed (tvjp) + 2 passed (tv-player)、0 failed。
- 残っている点: `drive_player` 経由で再生した場合、`__tvAutoplay.soundOn` が `false` のままになる場合がある (動画自体は `muted: false`。既存の報告上の癖で、今回の範囲外のため修正していない)。TVer の年齢アンケートは初回プロファイルでのみ出るため、回答済みプロファイルでは表示されない。

## 次/前のチャンネル API (n3、2026-12-24)

- 2026-12-24 ~16:22 JST の指示の項目3を実装した。次の・前のチャンネルへ移動する API を追加した (FFI 2 関数、計 26 関数)。
- 「次/前」の意味: 現在のチャンネルのジャンルの一覧の中での次/前で、末尾で折り返す。一覧は GUI のチャンネル表示と同じ順序 (1seg を先に、次に Web、どちらも地域順: 国内・海外・アジア・韓国・中国・英語の順。同じ地域では channels.toml の順)。再生中のチャンネルが無い場合は、選択中のジャンルの先頭 (次) / 末尾 (前) が対象になる。
- 共有ロジック (`src/config.rs`): GUI とヘッドレスセッションが同じ一覧を歩くよう、順序の計算を `Config` に置いた。`region_order` を `src/app.rs` から移動 (テストも一緒に移動)、`GenreChannel` (一覧の 1 項目。`is_headless_playable()` は selenium-chrome の Web チャンネルのときだけ真)、`Config::channels_in_genre` (1 ジャンルの一覧を GUI の表示順で返す)、`Config::neighbour_channel` (指定 id の次/前。1 チャンネルだけのジャンルでは自分自身を返す。未知の id は `None`)。
- アプリ側 (`src/app.rs`): `ViewerApp::play_next_channel()` / `play_prev_channel()` を追加 (後のメディアキー ⏭ / ⏮ のワーカーがこの名前で呼ぶ)。再生中のチャンネルのジャンルで `neighbour_channel` を引き、1seg なら `start_channel`、Web なら `start_web_channel` で切り替える。GUI への結び付け (ボタン・メディアキー) はまだ無い (後の項目)。
- FFI (`src/ffi.rs`): `tvjp_play_next` / `tvjp_play_prev` を追加。セッションの Chrome を終了し、同じ使い捨てプロファイルで新しいヘッドレス Chrome を起動して次の/前の Web チャンネルを再生する。起動時の channels.toml を読み直す。1seg や selenium-chrome 以外の項目は飛ばし、飛ばした id を `"skipped"` に入れて `{"ok": true, "channel_id", "channel_name", "previous_channel_id", "skipped": [...]}` を返す。`TvjpSession` に起動時の channels.toml パスと現在のチャンネル (id, 名前) を `Mutex` で持たせ、`tvjp_play_start` の Chrome 起動は `start_headless` に切り出して切替と共有した。
- Python 側 (`python/src/tvjp/__init__.py`): `Session.next()` / `prev()` を追加。`python/check_api.py` も拡張した (`--play` 時に next で同じジャンルの Web チャンネルへ移り、state が一致することと、prev で元のチャンネルに戻ることを確認する。隣の id はライブ編成で変わるため固定値では assert しない)。
- 検証: cargo test --workspace --release は 81 passed (tvjp、新規 4 件を含む) + 2 passed (tv-player)、0 failed。--features wayland も同じく 81 + 2 passed。--no-default-features は 78 passed + 2 passed、0 failed。TVJP_LIB_PATH=target/release/libtvjp.so python3 python/check_api.py --play abema-news が ALL CHECKS PASSED (next で abema-news から news-plus へ移り、state が一致、同ジャンル、prev で abema-news に戻ることを確認。~/.local/lib/tvjp/libtvjp.so は旧版のため TVJP_LIB_PATH で新規ビルドを指定した。click_video は ABEMA のオーバーレイで intercept されスキップ — 項目1と同じページ側の条件)。検証はヘッドレス再生のため表示サーバに依存しない (GUI への結び付けはまだ無いため Wayland/weston での GUI 検証は行っていない)。main 20fef0c へ rebase 済み (競合は CHANGELOG.md のみ解消)。
- GitHub リリースは作成していない。deb はリビルドしていない。

## Python API の拡充 (項目1、2026-12-24)

- 2026-12-24 の指示の項目1を 2026-12-24 に実装した。Python API (項目3) に 11 関数を追加し、計 24 関数にした。流儀は項目3と同じ (JSON 境界、パニックは FFI 境界で捕捉)。
- 追加した FFI 関数 (`src/ffi.rs`): `tvjp_genres` (ジャンル 11 件を GUI のラジオボタン順で返す)、`tvjp_channel` (ID 指定で 1 チャンネル取得、`kind` は `1seg` / `web`)、`tvjp_config` (channels.toml の設定の読み取り)、`tvjp_set_audio_mode` (1seg 音声モード `stereo` / `main` / `sub` の設定。GUI の音声モードボタンと同じで `Config::save_audio_mode` で書き戻す。パス指定時はそのファイル、NULL 時は GUI と同じ書き込み先)、`tvjp_chrome_version` (使うブラウザの名前・バージョン・Widevine 可否)、`tvjp_play_video` (メイン `<video>` の状態。選択規則はプレイヤー駆動と同じ)、`tvjp_play_pause` / `tvjp_play_resume` (一時停止・再開。`play()` は Promise のため `execute_async` で解決・拒否を待つ。拒否するプレイヤーでは返値の `paused` が true のまま)、`tvjp_play_mute` / `tvjp_play_volume` (ミュート・音量。返値は実際の状態)、`tvjp_play_click_video` (最初の `<video>` 要素の Selenium element click。DRM テストと同じ `ChromeBackend::click_video`。他の要素が中心を覆うと intercept エラーになる)。
- Python 側 (`python/src/tvjp/__init__.py`): `Tvjp.genres()` / `channel(id)` / `config()` / `set_audio_mode(mode)` / `chrome_version()` と `Session.video()` / `pause()` / `resume()` / `mute(muted=True)` / `volume(level)` / `click_video()` を追加。`python/check_api.py` も拡張した (ジャンル、ID 指定取得、設定の読み取り、一時ファイルでの音声モード往復、Chrome バージョン、`--play` 時のセッション制御)。
- 追加しなかったもの: 全画面の API (ヘッドレスでは表示が無いため無意味)、チャンネル更新の進捗・状態 (`run_refresh` は同期関数で進捗のフックが無い。非同期 refresh は今後の課題)、1seg の再生・受信状態 (1seg 再生は GUI が必要で Python API からはできない。プレイヤー自体の有無は `tvjp_diagnostics` の `backends` で分かる)。
- 検証: `cargo build --workspace --release` 成功 (警告なし)。`cargo test --workspace --release` は 78 passed (tvjp、新規 FFI 6 件を含む。項目3時点は 72 件) + 2 passed (tv-player)、0 failed。`python3 python/check_api.py --play abema-news` が全チェック PASS (ジャンル 11 件、ID 指定取得、設定の読み取り、一時ファイルでの音声モード往復、Chrome バージョン、ヘッドレス ABEMA NEWS 再生。セッション制御も確認: `video()` で再生中、`pause()` で paused、`resume()` で再開、`mute(True)` で muted、`volume(0.5)` で 0.5、`mute(False)` で unmute)。`click_video` は ABEMA のチュートリアルオーバーレイが中心を覆っていたため 6 回リトライしても intercept され、チェックはスキップした (ページ側の条件で、API の失敗ではない。`tvjp_play_click_video` は intercept をエラーとして正直に返す)。検証はヘッドレス再生のため表示サーバに依存しない (GUI 検証は行っていないため Wayland/weston でのやり直しは不要)。
- GitHub リリースは作成していない。deb はリビルドしていない。

## 1seg 再生ライブラリのリネーム libtv_player.so → libtvjp_oneseg.so (2026-12-24)

- 2026-12-24 の指示の項目4を実装した。1seg 復号用 cdylib のファイル名を `libtv_player.so` から `libtvjp_oneseg.so` に改名した。
- 変更範囲: `player/Cargo.toml` の `[lib]` に `name = "tvjp_oneseg"` を追加 (クレート名 `tv-player` は変更なし)。`src/player_lib.rs` の `LIB_FILE_NAME` と探索順・テスト。`Makefile` のインストール/アンインストール規則。`scripts/build-deb.sh` (ステージング先・個人パス検査の除外)。`src/player.rs` / `Cargo.toml` / `README.md` / `AGENTS.md` / `SPEC.md` の参照。C ABI シンボル (`tv_player_*`、ABI バージョン 1) と環境変数 `TVJP_PLAYER_LIB` は変更なし。`libtvjp.so` (項目3) には触れていない。`src/ffi.rs` / `python/` には触れていない。
- 古い `.so` の扱い: `make install` は `$(LIBDIR)` に残る旧名 `libtv_player.so` を除去してから新名をインストールする (`uninstall` も両名を除去)。deb のアップグレードでは新バージョンに含まれない旧名ファイルは dpkg が除去することをダミーパッケージ (1.0→2.0) で実証した。deb 自体はリビルドしていない (バージョン未指定のため)。
- 検証: `cargo build --workspace --release` 成功 (警告 0 件)。`libtvjp_oneseg.so` (1,804,664 バイト) が生成され、`libtv_player.so` は `target/release/` に生成されなかった。`cargo test --workspace --release` は 72 passed (tvjp) + 2 passed (tv-player)、0 failed、11 ignored。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。`make install` 完了 (旧名ファイルの除去を確認、新名 1,804,664 バイト、channels.toml は保持)。インストール済みバイナリの `--diagnostics` で `player_lib` が新名のパスを指すことを確認 (1seg 9ch / Web 141ch)。GUI: Wayland 側 (ネストした weston、headless バックエンド、1280x720) でワンセグ ch27 がライブ再生 (●ロック、320x180、15.0fps、1167 フレーム表示、NHK携帯G・東京)。X11 フォールバック (Xvfb :98) でも同じくライブ再生 (●ロック、14.98fps、717 フレーム表示)。終了はいずれもクリーンで tvjp / rx1seg の残存なし。
- GitHub リリースは作成していない。deb はリビルドしていない。

## pip wheel (項目4、2026-12-24)

- 2026-12-19 の指示の項目4を 2026-12-24 に実装した。pip wheel を作り、pip 経由でインストールできるようにした。
- パッケージングは setuptools を選択 (maturin は不採用)。maturin は未インストールで、wheel ビルド時に Rust をコンパイルするモデルが「事前ビルドの `.so` を運ぶだけ」の設計と合わない。ビルドコマンドは `python3 -m pip wheel --no-deps --no-build-isolation -w dist .`。バージョンは `0.7.0.dev0` (0.6.0 リリース後の開発版)。
- 構成: `python/pyproject.toml`、`python/setup.py` (ビルド時に `target/release/libtvjp.so` をパッケージ内にコピー)、`python/MANIFEST.in`、wheel 用 `python/README.md`、パッケージ `python/src/tvjp/` (`__init__.py`、`__main__.py`、`_cli.py`、`libtvjp.so`)。旧 `python/tvjp.py` は `src/tvjp/__init__.py` へ移設した。`tvjp` コンソールスクリプト付き (Rust バイナリがあれば exec し、なければ Python の簡易チェック)。
- 検証: venv への pip install とスモークテストが全て PASS (`import tvjp` で wheel 同梱の `.so` を使用、チャンネル 1seg 9件・Web 141件、診断情報、コンソールスクリプトの exec 経路とフォールバック経路の両方)。ヘッドレス ABEMA NEWS 再生を確認 (`paused: false`、`readyState: 4`、`currentTime` が進む)。`cargo test --workspace --release` は 72 passed (tvjp) + 2 passed (tv-player)、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム。
- 検証中に見つけた不具合と修正: `python -m tvjp --play` のスモークチェックの JS が `querySelector(video)` と引用符なしで "video is not defined" になり、さらに再生開始直後の1回読みでは `<video>` がまだ無い (None) ため、引用符付きに修正し、再生中になるまで最大60秒ポーリングするようにした。
- 作業の中断と再開: wheel ビルド直後の結果に対して実行リスクチェックが2回発動し、検証とコミットが止まった。Kimura の go-ahead (2026-12-24 14:59 JST) に基づき再開した。
- GitHub リリースは作成していない。PyPI への公開もしていない。deb はリビルドしていない。

## 共有ライブラリ化と Python API (項目3、2026-12-19)

- 2026-12-19 の指示の項目3を 2026-12-24 に実装した。`tvjp` バイナリを薄いラッパーにし、アプリの大部分を共有ライブラリに移して、Python API を付けた。
- 構成: `src/lib.rs` がライブラリクレート (旧 `src/main.rs` の全内容。`main()` は公開関数 `run()` に)、`src/main.rs` は `tvjp::run()` を呼ぶだけ。`Cargo.toml` の `[lib]` は `crate-type = ["rlib", "cdylib"]`。C ABI は `src/ffi.rs` (`tvjp_*` 関数群)、Python ラッパーは `python/tvjp.py` (ctypes、純 Python)。検証スクリプトは `python/check_api.py`。
- 提供形態は (a) rlib + cdylib を選択 (バイナリが libtvjp.so を動的リンクする (b) は不採用)。バイナリは rlib を静的にリンクして自己完結を維持し、CLI の起動経路を変えない。`.so` は Python 用にだけ提供する。`ldd` でバイナリが `libtvjp.so` も `libav*` もリンクしないことを確認した。
- バインディングは C ABI + ctypes を選択 (PyO3 / maturin は不採用)。Python 開発ヘッダも maturin も不要で、同じ `.so` がどの CPython 3.x でも使える。項目4 (pip wheel) は `.so` + 純 Python ラッパーを運ぶだけで、インストール時のコンパイルが不要。
- Python API: バージョン、チャンネル一覧、診断情報、Wayland 状態、chromedriver、チャンネル更新、ヘッドレス再生 (開始・状態・JS 実行・停止)。再生はセッションごとの使い捨て Chrome プロファイルで行い、GUI のプロファイルや再生中の GUI 再生に触れない。1seg の再生は GUI が必要なため Python API ではエラーになる。
- インストール: `make install` と deb は `libtvjp.so` を `libtv_player.so` と同じ `$(PREFIX)/lib/tvjp/` (deb では `/usr/lib/tvjp/`) に入れる。`build-deb.sh` も更新した (個人パス検査の対象にも追加)。
- 検証: `cargo build --workspace --release` 成功 (既定・wayland あり、警告なし)。`cargo build --workspace --release --no-default-features` も成功。`cargo test --workspace --release` は 72 passed (tvjp、新規 FFI 7 件を含む) + 2 passed (tv-player)、0 failed。`--no-default-features` のテストは 69 passed、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム。Python API は `python3 python/check_api.py` が全チェック PASS (`--play abema-news` でヘッドレス再生も確認: `<video>` が再生中)。Xvfb 下の GUI テスト: ワンセグ ch27 ライブ再生、ABEMA NEWS 再生中、TVer 日テレ系はタイル表示まで確認 (この時間帯はライブ番組なし)、NHK ONE はログイン壁まで確認。DRM 軽量化テストは TVer の VOD エピソードが 150 秒以内に再生開始せず失敗したが、無変更の 92334c2 でも同じ失敗を再現したため項目3の回帰ではない (詳細は SPEC.md)。
- GitHub リリースは作成していない。`make install` はしていない (統合時に行う)。deb はリビルドしていない。

## デバッグコマンドへの Wayland 関連情報の追加 (2026-12-19、項目1)

- デバッグ機構に Wayland 関連の情報を追加した (2026-12-19 の指示の項目1)。`tvjp --diagnostics` にトップレベルの `wayland` セクションを追加 (feature、WAYLAND_DISPLAY、XDG_SESSION_TYPE、XDG_RUNTIME_DIR、ソケットが置かれる runtime_dir、embedded_server_would_run。既存フィールドは変更せず追加のみ。`--diagnostics` はサーバを起動しないためライブ状態は含まない)。
- ライブ状態を見る専用方法として `tvjp --wayland-status` を追加 (静的な `wayland` セクション + 実行中の GUI のデバッグ状態ファイルから読んだ `live`: debug_state_file、found、gui_running、embedded_wayland、web_tile。ファイルが無ければ reason を出す。GUI もサーバも起動せず、終了コードは常に 0)。
- デバッグ状態ファイルの `chrome.embedded_wayland` に `socket_path` (フルパス) と `frame_serial` (最新フレームのシリアル。フレームが流れているかの確認用) を追加。
- ハーネスに `scripts/gui-debug.sh wayland` を追加 (外側セッションの WAYLAND_DISPLAY / XDG_SESSION_TYPE / XDG_RUNTIME_DIR、ランタイムディレクトリ内の `tvjp-wayland-*` ソケット一覧、`tvjp --wayland-status`、デバッグ状態ファイルの要約)。`status` にも Wayland 要約を出し、`dump` には `wayland-status.json` を追加した。
- Xvfb 下では Wayland セッションが無いため embedded_wayland は無しになるのが期待結果 (X11 経路)。Wayland 経路のライブ確認はネストした weston か実機デスクトップで行う (未実施)。
- 検証: `cargo build --workspace --release` 成功。`cargo test --workspace --release` は 65 passed (tvjp) + 2 passed (tv-player)、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム。DRM 軽量化テスト PASS (66.88 秒)。Xvfb 下の GUI テストは各サービス 1 チャンネルずつ確認。

## Embedded Wayland Server をピクセルパーフェクトに (2026-12-19)

- 「ピクセルパーフェクト」を定義した (SPEC.md): (1) サーフェス==タイル 1:1 (configure サイズがタイル矩形の物理ピクセル数と一致)、(2) 描画 1:1・レターボックスなし (paint_rect==tile_rect)、(3) クリック ±0px (アスペクトフィットによる換算なし)、(4) リサイズ・スケールファクタ変化でも (1)〜(3) が保たれること。
- 描画を 1:1 にした (`src/app.rs`): Embedded Wayland 経路では 16:9 の `size` への収めをやめ、タイル矩形を有効領域全体とした (`show_web_video_wayland` + `web_tile_rect`)。タイル矩形は物理ピクセルで整数になるようスナップする (幅・高さ × pixels_per_point を四捨五入)。サーフェス==タイルのためテクスチャのアスペクト比がタイルと等しくなり、`fit_to_exact_size` のアスペクトフィットが恒等写像になってレターボックスが消えた。CEF 経路は従来通り 16:9 のまま。`[wl] web tile geometry` ログに `paint_is_tile` を追加。
- F11 解除時の (16, 34) ズレを直した (`src/wayland_embed.rs`): 埋め込みサーバが zxdg_decoration_manager_v1 (xdg-decoration unstable v1) を提供し、toplevel の装飾を常にサーバーサイドモードに configure する。Chrome は全画面解除後もクライアントサイド装飾を描かず、サーフェスは configure サイズのまま、ビューポート原点は (0, 0) のままになる。0.6.0 の既知の制限は解消。
- プローブを拡張した (`src/wayland_embed.rs`): ピクセルパターン 1:1 チェック (1px 赤縦線・青横線・マゼンタ 3x3・背景白)、リサイズチェック (途中での set_size)、F11 トグルチェック (`probe_chrome_f11_toggle` 新規) を `probe_run` に追加。プローブページに `overflow:hidden` を付け、パターン用の 2000px 線がスクロールバーを出さないようにした。
- 検証: `cargo build --workspace --release` 成功 (警告は既存の2件のみ)。`cargo test --workspace --release` は 62 passed (tvjp) + 2 passed (tv-player)、0 failed。ライブ Chrome プローブ 5 件 PASS (46.23 秒)。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (71.52 秒)。ネストした weston (headless、1280x720) の統合アプリで TVer 日テレ系・ABEMA NEWS・NHK ONE がいずれも played=true / soundOn=true / fullscreen=true、タイル 960x470 で target / configured / frame がいずれも 960x470、paint_is_tile=true を確認。X11 回帰 (Xvfb :101): 同じ 3 サービスが played=true / soundOn=true / fullscreen=true、ワンセグ ch27 ライブ再生 (●ロック、320x180、15.0fps、スクリーンショットでも確認)。
- 未確認: 実機デスクトップでの最終確認は Kimura の作業。特に実機のスケールファクタ (pixels_per_point が 1.0 以外) での 1:1 はプローブ環境では確認できていない。診断手順: `TVJP_DEBUG_STATE` を指定して起動し、`web_tile` (tile_rect / pixels_per_point) と `chrome.embedded_wayland` (target / configured / frame がタイルと一致すること) を見る。`RUST_LOG=debug` で `[wl] web tile geometry` (paint_is_tile=true) を確認できる。
- deb はリビルドしていない。`make install` はしていない (他ワーカーとの衝突回避)。GitHub リリースは作成していない。

## 0.6.0 として GitHub リリース (2026-12-19)

- tvjp 0.6.0 の GitHub リリース。deb（`tvjp_0.6.0-1_amd64.deb`、`tvjp-debug_0.6.0-1_all.deb`）を GitHub リリースに添付した。PPA は未定。
- バージョンを 0.5.0 から 0.6.0 に上げた（deb リビジョンは新しい上流バージョンのため -1 に戻した）。
- Embedded Wayland Server を標準で有効にした（`wayland` feature がデフォルトに。`make install FEATURES=wayland` は不要。`--no-default-features` で外せる）。Wayland セッションでは Chrome が tvjp 内蔵の Wayland サーバで動き、タイルに表示される。X11 経路は残し、切り替えは `WAYLAND_DISPLAY` の有無のみ。サーバ起動失敗時は X11 方式にフォールバックする。
- chromedriver は同梱しない（0.5.0 からの方針。ブラウザのバージョンは環境で変わるため、インストール済み Chrome に合うものを自動ダウンロードする）。
- 既知の制限：F11 で Chrome の全画面を解除するとクリックが (16, 34) ずれる。Chromium では DRM（TVer/ABEMA/NHK ONE）が再生できない。
- インストール：`sudo dpkg -i ~/tvjp/deb/tvjp_0.6.0-1_amd64.deb ~/tvjp/deb/tvjp-debug_0.6.0-1_all.deb`（実インストールと実ユーザーでの確認は実機での作業が必要）。
- 検証: `cargo build --workspace --release`（既定＝wayland入り）成功（20.20秒、警告は既存の2件のみ）。`cargo test --workspace --release` は 62 passed（tvjp）+ 2 passed（tv-player）、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム（packets=1108、audio 663、NHK携帯G・東京）。DRM 軽量化テスト PASS（57.32秒）。X11 回帰（Xvfb :103）：ワンセグ ch27 ライブ再生（ロック、15.0fps）、TVer 日テレ系・ABEMA SPECIAL 2・NHK ONE（NHK G）はいずれも played=true / soundOn=true / fullscreen=true。初回コピー検証（新規ユーザー相当、cwd を /tmp にして起動）：`~/tvjp/channels.toml` がシステム既定から初回コピーされ（内容一致）、ワンセグ ch27 がライブ再生（ロック、14.9fps、1241フレーム表示。1回目はチューナーのロックが取れずフレームが出なかったが、再実行でロックした一時的なもの）。ネストした weston での Wayland 経路：TVer 日テレ系がタイルに表示（960x470、frame_serial 667、embedded_wayland はクライアント 2・toplevel_mapped=true・target/configured/frame いずれも 960x470、drive_player は played=true / soundOn=true / fullscreen=true）。ワンセグ ch27 も同じ weston 内でライブ再生（ロック、15.0fps）。ライブ Chrome プローブ 4 件 PASS（probe_chrome_tile_size_1324x764 / probe_back_forward / probe_chrome_app_mode / probe_chrome_start_fullscreen、28.84秒）。`--no-default-features` ビルドも成功（wayland を外せる構成を維持）。

## 0.5.0 として GitHub リリース (2026-12-19)

- tvjp 0.5.0 の初回 GitHub リリース。deb（`tvjp_0.5.0-1_amd64.deb`、`tvjp-debug_0.5.0-1_all.deb`）を GitHub リリースに添付した。PPA は未定。
- バージョンを 0.2.0 から 0.5.0 に上げた（deb リビジョンは新しい上流バージョンのため -1 に戻した）。
- chromedriver の同梱をやめた（2026-12-19 の方針変更。ブラウザのバージョンは環境で変わるため、同梱したドライバがユーザーの Chrome と合わないことがある）。deb / `make install` ともに同梱しない。インストール済みの Chrome に合う chromedriver は初回利用時に Chrome for Testing から自動ダウンロードする（`~/.cache/selenium/chromedriver/linux64/<バージョン>/chromedriver`）。検索順の同梱パス（`<exe-dir>/../lib/tvjp/chromedriver`、`/usr/lib/tvjp/chromedriver`）は残す。旧 deb を入れた環境に残っているドライバが合えばそのまま使え、合わなければバージョン照合で使われずダウンロードに進むため。エラーメッセージも同梱を前提としない文言に変えた。
- このリリースに含まれる主な変更：Embedded Wayland Server（Chrome を tvjp 内蔵の Wayland サーバで動かす。wayland feature はオプトイン）、chromedriver の同梱廃止（バージョン照合・ダウンロードフォールバックが取得手段）、Wayland でのクリック座標ズレの修正（サーバ側全画面化、描画矩形を通した入力変換）、マウスの戻る・進むボタン対応（BTN_BACK 0x116 / BTN_FORWARD 0x115）、別ユーザーでの実行の再調査とエラーメッセージの日本語化・対処法ヒント追加。
- 既知の制限：F11 で Chrome の全画面を解除するとクリックが (16, 34) ずれる。Chromium では DRM（TVer/ABEMA/NHK ONE）が再生できない。
- インストール：`sudo dpkg -i ~/tvjp/deb/tvjp_0.5.0-1_amd64.deb ~/tvjp/deb/tvjp-debug_0.5.0-1_all.deb`（実インストールと実ユーザーでの確認は実機での作業が必要）。

## Embedded Wayland Server のクリック座標ズレの修正 (2026-12-19)

- 実機フィードバック (2026-12-19 ~14:18 JST): 前回の修正 (サーバ側全画面化) 後も、実機デスクトップ (Wayland GNOME、1920x1080@60、scale 1.0) で Embedded Wayland Server 経由の Chrome のクリック着地が目立ってずれる。キーボードは前回の修正で問題なし。
- 原因は 2 つ。 (1) `follow_chrome` (`src/app.rs`) がタイルの画面上の位置 (`ViewportInfo::inner_rect`) を要求してからサイズを決めていたが、Wayland では winit の `inner_position()` が失敗して `inner_rect` が None になるため、`set_size` が一度も送られず、サーフェスが 1280x720 の既定のままだった (タイルが 960x518 でも 1324x764 でも)。egui-winit 0.38 のソースで確認。 (2) 入力変換が Image の Response 矩形を使っていたが、`ui.centered_and_justified` が Response 矩形をタイル全体に引き伸ばす一方、egui 0.38 の `Image::ui` はテクスチャを要求した 16:9 の `size` にアスペクトフィットさせて Response 矩形の中央に描く (`allocate_exact_size` が `align_size_within_rect(calc_size, response_rect)` を返す) ため、実際の描画矩形は Response 矩形より小さく、レターボックス分のズレが出ていた。実測 (修正前、960x518 タイル): ボタン中心へのクリックがサーフェス (217.3, 329.4) に送られ、ページ (200, 330) に対して +17.3 px ずれていた。修正 (1) 後も (211.0, 326.0) で +11.0 px / -4.0 px 残っていた。
- 修正: (1) Wayland 経路では `inner_rect` を要求せず、タイルのサイズだけで `set_size` を送る (位置は不要。X11 経路は従来通り `inner_rect` を使う)。(2) `web_paint_rect()` (`src/app.rs`) で描画矩形 (テクスチャを `size` にアスペクトフィットさせ Response 矩形の中央に置いたもの) を求め、Wayland への入力転送 (`forward_web_input`) はその矩形を通して変換する。`chrome_tile_rect` (set_size・X11 配置・デバッグ状態用) は Response 矩形のまま。あわせて、500 ms キープアライブによる `set_size` 再送でサイズが変わっていないのに configure を送り直していたのをやめた (サイズ変化時のみ `needs_configure` を立てる。修正前は同じ configure が 500 ms ごとに送られ、3 分で 259 回になっていた)。
- 診断情報の追加: `TVJP_DEBUG_STATE` の `web_tile` (tile_rect / pixels_per_point) と `chrome.embedded_wayland` (target_size / configured_size / frame_size / last_pointer) に加え、`[wl] web tile geometry` デバッグログで Response 矩形 (img_rect) と描画矩形 (paint_rect)、avail / size / web_size を出す。`[wl] tile->surface set_size` / `[wl] resize target` / `[wl] configure` / `[wl] frame size now` / `[wl] pointer button` のログも追加。
- 検証: サーバ側の確認として ignored のライブ Chrome プローブテスト `probe_chrome_tile_size_1324x764` を追加 (`src/wayland_embed.rs`、`probe_run` をサイズ引数付きに一般化)。1324x764 の configure でもフレーム 1324x764・クリック 1:1 着地を確認 (PASS)。既存プローブ `probe_chrome_app_mode` / `probe_chrome_start_fullscreen` / `probe_back_forward` も PASS。ネストした weston 上の統合アプリでプローブページを使った end-to-end クリック確認: ボタン中心 (200, 330) に画面クリックするとページ (199, 328) に着地 (誤差 -1, -2 px)、タイル端付近 (900, 450) では (899, 449) に着地 (誤差 -1, -1 px)。`cargo build --workspace --release` 成功 (既定・wayland feature ありの両方)。`cargo test --workspace --release` は既定 59 passed (tvjp) + 2 passed (tv-player)、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (72.04 秒)。
- 未確認: 実機デスクトップでのクリック確認は Kimura の作業。タイルが 1324x764 の実機でも、描画矩形を通した変換のため理論上は同じ精度になるはずだが、実機のウィンドウサイズ・スケールが変わっても正しいことは実機での確認が必要。診断手順: `TVJP_DEBUG_STATE` を指定して起動し (`TVJP_DEBUG_STATE=~/.cache/tvjp/debug-state.json`)、`web_tile.tile_rect` と `chrome.embedded_wayland` (target / configured / frame がタイルと一致すること、last_pointer がクリックしたページ座標に近いこと) を見る。`RUST_LOG=debug` で `[wl] web tile geometry` (img_rect と paint_rect の差がレターボックス量) を確認できる。
- deb はリビルドしていない。`make install` 完了 (既定・wayland feature ありの両方、channels.toml は保持)。インストール済みバイナリは wayland feature あり (実機は Wayland GNOME のため wayland ビルドを最後に入れた)。


## マウスの戻る・進むボタン対応 (Embedded Wayland Server) (2026-12-19)

- 実機フィードバック (2026-12-19 ~14:18 JST): マウスの戻る・進むボタンが効かない (ブラウザの履歴を戻る・進む操作ができない)。キーボードは前回の修正で問題なし。
- 原因: `forward_web_input_wayland` (`src/app.rs`) が egui のポインタボタン Primary / Secondary / Middle しか読んでおらず、戻る・進むボタン (egui PointerButton::Extra1 / Extra2) を wl_pointer に送っていなかった。埋め込みサーバ側はボタン値をそのまま `wl_pointer.button` に渡すため、サーバ側の対応漏れはなかった。
- 経路の確認 (ソースで確認): winit 0.30.13 の Wayland バックエンドが wl_pointer の BTN_BACK (0x116) / BTN_FORWARD (0x115) を MouseButton::Back / Forward に変換し、egui-winit 0.38 がそれを egui PointerButton::Extra1 / Extra2 に変換する。X11 方式では Chrome が別ウィンドウのためボタンは X サーバ経由で直接 Chrome に届き、転送は不要 (X11 側の対応なし)。
- 修正: `forward_web_input_wayland` で Extra1 / Extra2 の pressed / released を読み、BTN_BACK (0x116) / BTN_FORWARD (0x115) の wl_pointer ボタンイベントとして Chrome に送る。訂正: BTN_FORWARD は 0x115 で、0x117 ではない (0x117 は BTN_TASK。linux/input-event-codes.h で確認)。
- 検証: ignored のライブ Chrome プローブテスト `probe_back_forward` を追加 (`src/wayland_embed.rs`、ヘルパー `probe_button`)。2 ページ遷移後に BTN_BACK で前のページに、BTN_FORWARD で次のページに戻ることを確認 (PASS)。`cargo build --workspace --release` 成功 (既定・wayland feature ありの両方)。`cargo test --workspace --release` は既定 59 passed (tvjp) + 2 passed (tv-player)、wayland feature あり 62 passed + 2 passed、いずれも 0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (61.62 秒)。
- 未確認: 統合アプリでのタイル上の戻る・進むボタンの end-to-end 確認は未実施 (テスト環境に入力注入の手段がないため。サーバ→Chrome 方向はプローブで確認済み、egui→サーバ方向は egui-winit / winit のソース確認と既存ボタンと同じ経路であることによる)。実機デスクトップでの確認が必要。
- deb はリビルドしていない (別ワーカーが 0.2.0-4 としてリビルド済みのため)。現行 deb は `~/tvjp/deb/tvjp_0.2.0-4_amd64.deb` (+ `~/tvjp/deb/tvjp-debug_0.2.0-4_all.deb`)。インストールは `sudo dpkg -i ~/tvjp/deb/tvjp_0.2.0-4_amd64.deb ~/tvjp/deb/tvjp-debug_0.2.0-4_all.deb`。
## 別ユーザーでの実行の再調査とエラーメッセージの改善 (2026-12-19)

- 前回の修正 (chromedriver 同梱、channels.toml 未検出時のエラー表示) の後も、別ユーザーでチャンネルが表示されずチャンネル更新もできないと報告されたため再調査した。原因は deb の未インストールだった: インストールされている tvjp は 0.2.0-1 のままで (`dpkg -l tvjp` で確認)、0.2.0-3 は `deb/` にあるがインストールされていなかった。0.2.0-1 は chromedriver を同梱していないため `/usr/lib/tvjp/chromedriver` が存在せず、別ユーザーでは `chromedriver: null` / `selenium_chrome: false` となりチャンネル更新ができない。`/usr/share/tvjp/channels.toml` は 0.2.0-1 由来で存在し、インストール済みバイナリの `--diagnostics` でも新規ユーザー相当 (HOME を空の一時ディレクトリ) でもシステム既定から 143ch が読めるため、「チャンネルが全く表示されない」点は deb 未インストールだけでは説明できず、別ユーザーが実行したバイナリ (`/usr/bin/tvjp` か `~/.local/bin/tvjp` か) も含めて引き続き調査が必要。なお、調査中に実機の deb が 0.2.0-3 にインストールされた (実機での作業)。インストール後の確認: 新規ユーザー相当で `/usr/bin/tvjp --diagnostics` を実行し、chromedriver が `/usr/lib/tvjp/chromedriver` から解決され `selenium_chrome: true` になることと、channels.toml がシステム既定から読める (9ch / 141ch) ことを確認した。deb 0.2.0-3 の中身は事前に `dpkg-deb --contents` で確認済み (chromedriver は root:root 755、channels.toml は root:root 644 で全ユーザーから読める) で、`dpkg-deb -x` で展開したツリーから新規ユーザー相当で `--diagnostics` を実行して同じ結果になることも確認した。
- コードの修正: chromedriver がない場合のエラーメッセージを日本語で対処法付きにした (`src/chrome.rs` の `start_inner` と `run_driver` のエラー、`src/refresh.rs` の context)。チャンネル更新に失敗するとステータス行に「チャンネル更新に失敗: チャンネル更新用の Chrome を起動できません: Chrome (Selenium) が利用できません: ...deb を入れ直してください...」と出る。さらに、ドライバが壊れていて全セクションが失敗した場合は、要約の末尾に「chromedriver が起動しませんでした。deb パッケージでインストールした場合は deb を入れ直してください」と対処法を付けるようにした (`src/refresh.rs` の `driver_failed`)。channels.toml がどこにもない場合のエラーウィンドウは前回からあり、deb の入れ直しを案内する文言になっている。
- 検証: `cargo build --workspace --release` (既定・wayland feature ありの両方) 成功。`cargo test --workspace --release` は既定 59 passed (tvjp) + 2 passed (tv-player)、wayland feature あり 62 passed + 2 passed、いずれも 0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テストは初回 Twitch のみ失敗 (配信の読み込み遅延によるクリック失敗。TVer・ABEMA NEWS は再生、NHK ONE G/E は EME ok) したため再実行し PASS (100.76 秒)。Xvfb GUI (新規ユーザー相当、HOME を空の一時ディレクトリ): チャンネル表示 (ワンセグ 9ch + Web 140ch) を確認、ワンセグ ch27 がライブ再生 (ロック、320x180、約 15fps)、チャンネル更新が成功 (ABEMA 60ch / Rチャンネル 52ch / TVer 5ch / TBS FREE 1ch / YouTube ニュース 6ch。chromedriver はダウンロードフォールバックで取得)、TVer 日テレ系が Chrome で表示。システム既定からの初回コピーも別途確認 (cwd を /tmp にして起動し、`~/tvjp/channels.toml` が作成され、そこから読み込むこととワンセグ再生を確認)。壊れた chromedriver での更新失敗時の対処法ヒントも GUI で確認 (全セクション失敗の要約末尾に表示)。`make install` 完了 (既定・wayland feature ありの両方、channels.toml は保持)。deb を 0.2.0-4 に上げて再ビルド (`~/tvjp/deb/tvjp_0.2.0-4_amd64.deb`、`~/tvjp/deb/tvjp-debug_0.2.0-4_all.deb`)。インストールは `sudo dpkg -i ~/tvjp/deb/tvjp_0.2.0-4_amd64.deb ~/tvjp/deb/tvjp-debug_0.2.0-4_all.deb` で行うこと (実インストールと実ユーザーでの確認は実機での作業が必要)。
- 未確認: 別ユーザー (実ユーザー) での GUI 確認は、deb 0.2.0-4 のインストール後に実機で行う必要がある。「チャンネルが全く表示されない」点は、deb 未インストールだけでは説明できないため、再発する場合は別ユーザーが実行したバイナリと起動方法の確認が必要。

## Embedded Wayland Server の修正: マウスのズレ・キーボード・全画面化 (2026-12-19)

- 実機フィードバック (2026-12-19 ~08:20 JST、項目2) の 3 件を修正 (`src/wayland_embed.rs`)。
- マウスのズレ: 原因はタイル→サーフェス変換ではなく Chrome 自身のウィンドウ装飾。--app モードの Chrome は configure した 1280x720 の周囲に装飾 (左右 16px、上部 34px、下部 8px) を付けて 1312x762 のサーフェスにし、ビューポート原点が (16, 34) ずれるためクリックが外れた (実測: クリック (200, 330) がページ (184, 296) に着地)。タイル→サーフェス変換自体は正しかった。
- キーボードが効かない: 原因はフォーカス不足ではなくキーコードの二重 +8。wl_keyboard は生の evdev コードを送り、+8 するのはクライアント側 (Wayland Book)。従来は evdev+8 を送っていたため Chrome がさらに +8 して A→L のようにずれていた (実測: 38→'l'、48→'b'、46→'c'、56→無、24→'o'、Shift+38→'L')。`keycode_for_egui_key` を生 evdev を返すように修正。
- Chrome レベルの全画面化: 埋め込みサーバが toplevel を最初から全画面状態で configure する (クライアントの set/unset_fullscreen はその後も尊重するため F11 での出入りが可能)。Chrome 起動引数の変更は不要。全画面化で Chrome の装飾が消え、サーフェスが configure サイズと一致するためマウスのズレも同時に解消される。あわせて configure に Activated 状態を含め、キーマップの memfd を再バインド時に先頭へ巻き戻すようにした。`wl_keyboard.enter` は最初の入力時に遅延送信する (configure 時に即送ると Chrome に無視され、以後キーが一切届かなくなることをプローブで確認)。既知の制限: Chrome 側で全画面を解除すると装飾が復活し、タイル→サーフェス変換は surface==viewport を前提としているためクリックが (16, 34) ずれる。
- 検証: ignored のライブ Chrome プローブテストを追加 (`probe_chrome_app_mode` / `probe_chrome_start_fullscreen`、`keymap_inspection`)。実 Chrome を埋め込みサーバのクライアントとして起動し、outer==inner==1280x720・フレーム 1280x720、テキストフィールドへの A/B/O と Shift+A の入力、ボタン中心へのクリック着地を確認 (両プローブとも PASS)。ネストした weston 上の GUI でも TVer 日テレ系のクリック切替とタイルへの全画面表示を確認 (2026-12-19)。

## chromedriver のバージョン照合とダウンロードフォールバック (2026-12-19)

- snap chromedriver の調査 (Kimura のフィードバック項目1の前半): `/snap/bin/chromium.chromedriver` は ChromeDriver 159.0.8154.58 (Chromium snap 159.0.8154.58、latest/stable) で、Google Chrome 159.0.8154.107 とメジャーバージョンは一致する。ただし Google Chrome 用には使えない。snap のサンドボックス内からは実 Chrome が見えず、セッション作成が `session not created from unknown error: no chrome binary at /opt/google/chrome/chrome` で失敗する (2026-12-19 に chromedriver を直接起動して実測)。Chromium snap 自体との組み合わせは、素の curl 経由の headless テストでは `Chrome instance exited` で起動しなかった (直接 `chromium --headless --dump-dom` は動作するためテスト方法の問題の可能性が高く、原因は未特定)。アプリはプロファイルを `~/snap/chromium/common/tvjp-chrome` に置くため従来通り動作する (2026-12-18 に確認済み)。deb の Depends は `google-chrome-stable | chromium-browser` (どちらか一方) のため、Google Chrome を使う場合に chromium-browser を追加で入れる必要はなく、変更なし。同梱ドライバの最優先は変わらない。
- バージョン照合とダウンロードフォールバック (`src/chrome.rs` の `ensure_chromedriver`): 起動時に各候補の `--version` とブラウザのメジャーバージョンを照合し、合わない候補は使わない (`TVJP_CHROMEDRIVER` で明示されたものも照合の対象)。どの候補も合わない場合は、Chrome for Testing の latest-patch-versions-per-build から合うバージョンを引き、zip を `~/.cache/selenium/chromedriver/linux64/<バージョン>/chromedriver` (Selenium Manager と同じ配置) にダウンロードして使う。同じバージョンが既にキャッシュにあればダウンロードせずに再利用し、ダウンロードしたバイナリは `--version` で照合してから使う。ダウンロードに失敗した場合は警告ログを出して最初の候補を最後の手段として使う (クラッシュしない)。ブラウザのバージョンが取れない場合は照合せず最初の候補をそのまま使う (従来の動作)。`--diagnostics` は従来通り純粋な探索結果だけを出し、ダウンロードはしない。
- thirtyfour の調査 (Kimura の追加指示 2026-12-19 ~08:26 JST): thirtyfour 0.38 (Cargo.toml で指定しているバージョン。解決済み 0.38.3) には WebDriver マネージャ (`manager` feature、既定で有効) があり、`WebDriver::managed` / `WebDriverManager` が対応する chromedriver の自動ダウンロード・起動・終了管理をする。ただし tvjp では使っていない。理由は (a) ダウンロードだけを行う公開 API がなく、`launch()` はダウンロード・起動・セッションを一体で行うため、tvjp のプロセスグループ単位の起動・終了管理 (孤児 chromedriver/Chrome の始末) と両立しない、(b) キャッシュ配置が Selenium Manager ではなく `~/.cache/thirtyfour/drivers/...` である、の 2 点。ダウンロードは ureq + zip クレートで自前実装した (zip は直接依存に追加。ureq の既定のボディ上限 10MB では chromedriver の zip (約 15MB) が読めないため、ダウンロード時のみ上限を 64MB に上げている)。
- 単体テスト 8 件を追加 (`major_of_parses`、`major_matches_patch_difference`、`selenium_cache_path_layout`、`latest_patch_version_parses`、`find_cached_driver_picks_newest_matching_major`、`extract_chromedriver_zip_roundtrip`、`chromedriver_candidates_order`、`download_chromedriver_live`。最後の 1 件は実際のダウンロードを伴うため ignored)。
- 検証: `cargo build --workspace --release` 成功 (警告は既存の ClickVideo / click_video の 2 件のみ。`resolve_chromedriver_binary` の未使用警告は `#[cfg(test)]` で解消)。`cargo test --workspace --release` は 59 passed (tvjp) + 2 passed (tv-player)、0 failed、6 ignored (新テスト 7 件を含む。live ダウンロードテストは ignored のため別途実行し PASS)。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (94.71 秒)。ダウンロードフォールバックの end-to-end 確認: 偽の HOME にメジャー不一致のドライバ (158) だけを置いた状態で DRM 軽量化テストを実行し、159.0.8154.112 が `~/.cache/selenium/chromedriver/linux64/159.0.8154.112/chromedriver` にダウンロードされ、そのドライバで 5ch 全て PASS することを確認 (ダウンロード前は同じ条件で失敗し、原因は ureq のボディ上限だった。修正後に再実行し PASS)。Xvfb GUI (ハーネス、インストール済みバイナリ): ワンセグ ch27 がライブ再生 (14.9fps)、TVer フジ系はページ表示 (18:00 からの番組のスレート。再生自体は DRM テストで確認)、NHK ONE (NHK G) はライブ映像がタイルで再生 (9:13→9:15 で時刻・場面が進むことをスクリーンショットで確認。rx1seg は停止中のため Chrome の映像であることを確認済み)、ABEMA NEWS はライブ映像がタイルで再生。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。`make install` 完了 (バイナリ 42,772,856 バイト、libtv_player.so 1,802,672 バイト、chromedriver 28,401,632 バイト、インストール済み channels.toml は保持)。deb を 0.2.0-3 に上げて再ビルドし、`dpkg-deb --info` / `--contents` で確認 (バージョン 0.2.0-3、Depends は `google-chrome-stable | chromium-browser`、すべて root:root)。`dpkg-deb -x` で展開し、抽出バイナリの `--diagnostics` が git 5b14660、`selenium_chrome: true`、1seg 9ch / Web 141ch であることを確認。
- 注意: GUI テストの初回は、ハーネスが PATH 上の `/usr/bin/tvjp` (deb 版の古いバイナリ) を拾ってしまい、新バイナリでの確認になっていなかった。`TVJP_BIN=$HOME/.local/bin/tvjp` を指定して再実行し、新バイナリ (5b14660) での確認を取り直した。`sudo dpkg -i` での実インストールテストはできていない (パスワードなし sudo がないため)。deb への chromium-browser 依存の追加は不要と判断した (上記の通り OR 依存のため)。実機デスクトップでの確認は Kimura の仕事として残っている。

## 個人情報の除去 (2026-12-19)

- ドキュメント・スクリプト・テストから個人名・ユーザー名・ホスト名・個人パス・機器型番を除去し、一般化した表現 (`$HOME`、`/home/<user>`、`/run/user/<uid>`、ビルドマシン、実機など) に置き換えた。対象: AGENTS.md、SPEC.md、CHANGELOG.md (過去の記述の個人情報の除去は明示的な指示によるもの)、scripts/build-deb.sh、src/player_lib.rs (テスト)。git 履歴は書き換えていない (過去のコミットに含まれる名前はそのまま)。AGENTS.md の force push の規則も更新した (ローカルにバックアップを取った後なら可)。

## Embedded Wayland Server で Wayland 対応 (問題2) (2026-12-19)

- Wayland (GNOME) 環境では X11 のウィンドウ操作が使えず Chrome が連動しなかったため、tvjp 自身が最小限の Wayland サーバになる方式を実装 (godot_wayland を参考にした発想。`src/wayland_embed.rs`、新規 1500 行超)。`wayland` feature (既定で無効、オプトイン。CEF / Servo と同様)。wayland-server 0.31 + wayland-protocols 0.32 + xkbcommon を使い、smithay は使っていない (最小限のプロトコルだけなら直接実装で足り、依存関係とビルド時間を抑えられるため)。
- 提供するプロトコル: wl_compositor、wl_shm、wl_output、wl_seat (ポインタ + キーボード)、xdg_shell、wl_subcompositor、wl_data_device_manager (スタブ)。zwp_linux_dmabuf_v1 は提供しないため Chrome は wl_shm ソフトウェアバッファにフォールバックする。ソケットは `$XDG_RUNTIME_DIR/tvjp-wayland-<pid>` (未設定時は `/run/user/<uid>`)。Chrome は `--ozone-platform=wayland` + `WAYLAND_DISPLAY=<ソケット>` で chromedriver 経由で起動する。Chrome の shm バッファを RGBA に変換し、CEF と同じ `web` テクスチャとしてタイルに合成する。toplevel 以外のサーフェス (24x24 カーソル等) はフレームにしない。サブサーフェスは `set_position` を追跡して親フレームにブリットする。xdg_toplevel.configure でタイルサイズを Chrome に伝える。入力は egui のポインタイベントを wl_pointer に、egui::Key を evdev キーコード (+8) に変換して wl_keyboard に送る (xkbcommon で "us" キーマップを memfd 経由で渡す)。環境判定は `WAYLAND_DISPLAY` の有無のみ (GNOME Wayland では DISPLAY=:1 (Xwayland) も設定されているため)。サーバ起動失敗時は X11 方式にフォールバックする (警告ログ)。X11 方式はそのまま残し、Wayland 環境でのみ切り替える。
- `tvjp --diagnostics` に `wayland` / `embedded_wayland` を追加。`TVJP_DEBUG_STATE` に `chrome.embedded_wayland` (ソケット、クライアント数、toplevel マップ有無) と `web_tile` (タイルテクスチャのサイズ・フレームシリアル) を追加。単体テスト 2 件を追加 (`server_starts_and_stops`、`keycode_mapping`)。`Makefile` に `FEATURES=wayland` の説明を追加。
- 検証: `cargo build --workspace --release` (既定・wayland feature ありの両方) 成功、警告は既存の 2 件のみ。`cargo test --workspace --release` は既定 54 passed (tvjp 52 + tv-player 2)、wayland feature あり 56 passed (tvjp 54、新テスト 2 件を含む + tv-player 2)、いずれも 0 failed、5 ignored。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (102.94 秒)。Wayland (ネストした weston、headless バックエンド、1280x720): TVer 日テレ系・ABEMA NEWS・NHK ONE (NHK G) がいずれも played=true / soundOn=true / fullscreen=true、タイルテクスチャ 1324x764 のフレームシリアルが進むこと、embedded_wayland はクライアント 2・toplevel_mapped=true を確認。ワンセグ ch27 も同じ weston 内でライブ再生 (●ロック、320x180、15.0fps、NHK携帯G・東京)。X11 回帰 (Xvfb :101、ハーネス): TVer / ABEMA NEWS / NHK ONE が played=true、ワンセグ ch27 が ●ロック 15.0fps でライブ再生 (スクリーンショットでも確認)。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。`make install FEATURES=wayland` 完了 (バイナリ 42,986,032 バイト、libtv_player.so 1,802,672 バイト、chromedriver 28,401,632 バイト、インストール済み channels.toml は保持)。
- 未確認・制限: 統合アプリでのタイル上のポインタ・キーボード入力の end-to-end 確認は未実施 (テスト環境に入力注入の手段がない。キーマップ送信とキーコード変換は単体テストで確認済み)。Wayland 側の目視確認も未実施 (weston-screenshooter は headless バックエンドで幅 0 の assertion、wayland バックエンドで unauthorized、GNOME の D-Bus スクリーンショットは AccessDenied で撮影できなかったため)。実機デスクトップでの目視確認が必要。なお、この作業は先行ワーカーの未コミット変更を引き継いで完成させたもの (実装の大半は先行ワーカーのもの。引き継ぎ後に追加したのは debug-state への embedded_wayland / web_tile、サブサーフェスの set_position 追跡、警告の解消)。

## Wayland マルチディスプレイでの表示 (問題3の調査) (2026-12-19)

- 問題3の調査のみ (コードの修正なし)。透明になるという報告は推測 (「かもしれない？ (別の条件かも)」) で、原因の特定が目的。
- 前提: 実機のディスプレイは 2026-12-19 時点で 1 台のみ (単一ディスプレイ、1920x1080@60、scale 1.0)。マルチディスプレイの条件自体が現在の実機には存在しない。
- コード調査: src/main.rs は ViewportBuilder に with_transparent を指定しておらず (既定は不透明)、clear_color のオーバーライド・半透明テーマ・副ビューポートもない。eframe 0.38.0 の clear_color 既定値は alpha 180 だが、transparent が false の場合は egui-wgpu が alpha モード Auto (実質 Opaque) を選ぶため無視される。マルチディスプレイで透明になる既知の上流の問題は見つからなかった (eframe #9296 の occluded 時の空ウィンドウは副ビューポートの話で tvjp には無関係)。
- 検証 (weston 14.0.2、X11 バックエンド、Xvfb :100、2 出力: 1280x800 scale 1 + 1024x768 scale 2、背景を純緑に設定): 出力 2 (scale 2)・出力 1 (scale 1) のどちらで起動してもウィンドウは不透明に描画され、出力 2 → 出力 1 へのドラッグ移動後も不透明だった。ウィンドウ内の緑は ●ロック表示のみ。制限: X11 バックエンドでは出力 1 → 出力 2 へのライブ移動の確認ができていない (ドラッグ中のポインタが出力境界で止まる)。Mutter 実機でのマルチディスプレイ確認も未実施。
- ドキュメント: SPEC.md に「Wayland マルチディスプレイでの表示 (問題3の調査、2026-12-19)」節を追加。README.md は変更なし (Wayland 対応の状況は変わっていないため)。

## 別ユーザーでの実行 (chromedriver 同梱) と channels.toml 未検出時のエラー表示 (2026-12-19)

- 問題1の原因を特定: 別ユーザーでチャンネル更新ができなかったのは、chromedriver が `~/.local/bin` のユーザー個人のものだけで、別ユーザーにはドライバが見つからず selenium-chrome バックエンドが無効だったため (`tvjp --diagnostics` で `chromedriver: null`、`selenium_chrome: false`。新規ユーザー相当の HOME 空ディレクトリで再現)。システム全体の chromedriver は `/usr/bin/chromedriver` しかなく、これは Chromium snap のスタブで Google Chrome 用には使えない。channels.toml 自体は deb のシステム既定 (`/usr/share/tvjp/channels.toml`) から読め、初回コピーも動くことを確認。deb 未インストールなどで channels.toml がどこにもない場合は、従来は GUI が stderr のエラーだけで無言終了していた。
- 修正: deb と `make install` が Chrome for Testing の chromedriver を同梱し (`/usr/lib/tvjp/chromedriver` / `<prefix>/lib/tvjp/chromedriver`)、探索順に加えた (`src/chrome.rs` の `resolve_chromedriver_binary`: TVJP_CHROMEDRIVER → `~/.local/bin/chromedriver` → `<実行ファイルのディレクトリ>/../lib/tvjp/chromedriver` → `/usr/lib/tvjp/chromedriver` → PATH。ユーザー側のドライバが優先される。スタブ状のファイルは同梱パスでも使わない)。テスト 1 件を追加 (`chromedriver_search_packaged_driver`: 同梱パスの解決、ユーザー側の優先、絶対パスのフォールバック、スタブのスキップ)。
- channels.toml がどこにもない場合、理由と対処法を示す小さなウィンドウを出してから終了するようにした (`src/main.rs` の `missing_config_error` + `MissingConfigApp`)。
- `scripts/build-deb.sh`: chromedriver を同梱し、Chrome と同じメジャーバージョンであることを確認する (159)。deb リビジョンを -2 に上げた (`tvjp_0.2.0-2_amd64.deb`、`tvjp-debug_0.2.0-2_all.deb`)。copyright に chromedriver の BSD-3-Clause を追加。ビルド中の発見: chromedriver は `https://www.quad9.net/home/privacy/` という URL を含むため `/home/` の strings チェックが誤検出する (ビルダーの $HOME で判定するように変更)。ステージ済みファイルの検証はビルダーのホームパスとホスト名が含まれていないことを確認する (検出パターンはビルド時の $HOME とホスト名から動的に作る)。`Makefile`: `make install` で chromedriver を `$(LIBDIR)/chromedriver` に入れる (コピー元は `CHROMEDRIVER`、既定 `~/.local/bin/chromedriver`。見つからない場合は警告のみ)。
- ドキュメント: SPEC.md に deb の内容と chromedriver の探索順、別ユーザーでの実行の節を追加。README.md の chromedriver の記述を同梱に合わせて更新 (make install / deb / トラブルシューティング)。
- 検証: `cargo build --workspace --release` 成功 (警告は既存の 2 件のみ)。`cargo test --workspace --release` は 54 passed (tvjp 52 + tv-player 2)、0 failed、5 ignored (新テスト 1 件を含む)。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (108.34 秒)。deb の検証: `dpkg-deb --info` / `--contents` で確認 (バージョン 0.2.0-2、chromedriver 28,401,632 バイト、すべて root:root)。`dpkg-deb -x` で展開し、新規ユーザー相当 (HOME 空ディレクトリ) で `tvjp --diagnostics` を実行し、chromedriver が同梱パスで解決され `selenium_chrome: true` になることを確認 (修正前は `chromedriver: null`、`selenium_chrome: false`)。GUI (Xvfb :101、新規ユーザー相当 HOME=/tmp/fakehome): チャンネル一覧が表示され、初回起動で `/tmp/fakehome/tvjp/channels.toml` にコピーされること、チャンネル更新が成功すること (ABEMA 60ch / Rチャンネル 52ch / TVer 5ch / TBS FREE 1ch / YouTube ニュース 7ch)、TVer 日テレ系 (日テレNEWS24 スレート)、ABEMA SPECIAL (動く映像)、NHK ONE (NHK G、ライブ映像、driver played=true) が Chrome でタイルに再生されること、ワンセグ ch27 がライブ再生されること (●ロック、15.0fps、音声あり) を確認。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。channels.toml 未検出時のエラーウィンドウも確認 (bwrap で /usr/share/tvjp を隠し、実行ファイル隣の channels.toml もない状態で起動し、ウィンドウ表示と「閉じる」ボタンでの終了を確認)。`make install` 完了 (バイナリ 42,053,968 バイト、libtv_player.so 1,802,672 バイト、chromedriver 28,401,632 バイト、インストール済み channels.toml は保持)。
- 注意: 新規ユーザー相当の GUI テスト開始時は、別ワーカーの tvjp がドングルを使っていたため 1seg は ○同期のまま映像なしだった (そのワーカーの終了後に再試行し、●ロック・15.0fps で再生を確認)。`sudo dpkg -i` での実インストールテストはできていない (パスワードなし sudo がないため)。deb の 0.2.0-2 への実インストールと別ユーザーでの確認は実機での確認が必要。

## deb パッケージ (2026-12-19)

- channels.toml のシステム既定パスに対応: 探索順に `/usr/share/tvjp/channels.toml` を追加 (--channels 引数 → ./channels.toml → ~/tvjp/channels.toml → /usr/share/tvjp/channels.toml → 実行ファイルの隣)。システム既定から読み込んだ場合は GUI 起動時に初回だけ ~/tvjp/channels.toml へコピーし、以後はユーザー側のコピーを使う (`src/config.rs` の `writable_config`。コピー失敗時は警告ログを出して読み取り専用で継続し、クラッシュしない)。ヘッドレスモードではコピーしない。テスト 9 件を追加 (探索順、コピー動作、失敗時のフォールバック)。実装中に既存テスト `missing_channels_arg_falls_back_to_cwd` が `./channels.toml` と `channels.toml` の不一致で失敗したため、cwd_dir に空パスを渡して従来通りの表示に戻した。
- `scripts/build-deb.sh` を追加: `tvjp_0.2.0-1_amd64.deb` と `tvjp-debug_0.2.0-1_all.deb` を `deb/` に組み立てる (シンプルなバイナリ deb。PPA 向けソースパッケージではない。deb ファイルは git 管理外)。Rust の依存関係 (thirtyfour、eframe、tokio など) はビルド時に cargo が解決してバイナリに組み込むため、deb 化では個別のパッケージ化は不要。
- `tvjp` の内容: /usr/bin/tvjp (+ tv-viewer シンボリックリンク)、/usr/lib/tvjp/libtv_player.so、tvjp.desktop、tvjp.svg、/usr/share/tvjp/channels.toml (既定。conffile にはしない)、/usr/share/doc/tvjp/ に README.md・CHANGELOG.md・CC0-1.0.txt・copyright。control: Depends は `google-chrome-stable | chromium-browser`、libav* (libavformat62、libavcodec62、libavdevice62、libswscale9、libswresample6、libavutil60) と gr-isdbt-jp は Suggests (Recommends ではない)。postinst は update-desktop-database と gtk-update-icon-cache (利用可能な場合)。ldconfig は不要 (libtv_player.so は dlopen)。
- `tvjp-debug` の内容 (Architecture: all): /usr/bin/tvjp-gui-debug (scripts/gui-debug.sh のコピー)、/usr/share/doc/tvjp-debug/README。Depends は `tvjp, xvfb, maim, xdotool, x11-utils`。
- CEF は既定で無効のため、CEF ランタイムも WidevineCdm も含めない。FEATURES に cef を含むビルドはスクリプトが拒否する。組み立ては `dpkg-deb --root-owner-group -b` (root 以外でビルドしても所有者が root:root になるようにする)。umask でディレクトリが 775・ファイルが 664 になることがあったため、組み立て前にパーミッションを正規化する (ディレクトリ 755、実行ファイル 755、その他 644)。
- バイナリから個人パスを除くため、RUSTFLAGS の `--remap-path-prefix` に加えて CFLAGS/CXXFLAGS の `-ffile-prefix-map`/`-fdebug-prefix-map`/`-fmacro-prefix-map` でビルドする。RUSTFLAGS だけでは aws-lc-sys が C ソースパス (`__FILE__`) を .rodata に埋め込むため 103 件の `$HOME` 配下のパスが残った (strip しても消えない)。修正後のバイナリは `strings` で 0 件を確認。
- strings チェックのバグ修正 (テスト中に発見): `set -o pipefail` 下で `grep -q` は最初の一致で終了し、`strings` が SIGPIPE (141) で死ぬためパイプラインが非ゼロとなり、if が誤って通過していた。件数判定 (`grep -c`) に変更。
- ドキュメント: README.md に deb でのインストール方法を追記 (FFmpeg ライブラリの apt インストール、gr-isdbt-jp はリリースページの deb、chromedriver は別途)。SPEC.md に「deb パッケージ」節を追加 (ファイル配置、依存関係、channels.toml のシステム既定パス、ビルドスクリプトの使い方、リマップの仕組み)。AGENTS.md にビルド手順と channels.toml の探索順を追記 (120 行)。
- 検証: `cargo build --workspace --release` 成功。`cargo test --workspace --release` は 53 passed (tvjp 51 + tv-player 2)、0 failed、5 ignored (新テスト 9 件を含む)。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (108.05 秒)。`dpkg-deb --info` で control の内容 (バージョン 0.2.0-1、Depends、Suggests) を確認。`dpkg-deb --contents` でファイル配置を確認 (全て root:root)。`dpkg-deb -x` で展開し、`tvjp --diagnostics` が正しい JSON を出すことを確認 (version 0.2.0、player_lib 解決済み、1seg 9ch / Web 143ch)。lintian は検証環境に未インストールのため実行していない。GUI (Xvfb、ハーネス経由、新バイナリ): ワンセグ ch27 がライブ再生 (●ロック、15.0fps、音声あり。深夜 04:22 でも放送はやっていた)、TVer 日テレ系 (日テレNEWS24 スレート)、ABEMA SPECIAL (動く映像)、NHK ONE (NHK G、ライブ映像) が Chrome でタイルに再生。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。`make install` 完了 (バイナリ 42,046,112 バイト、libtv_player.so 1,802,672 バイト、インストール済み channels.toml は保持)。
- 注意: deb に入っているバイナリの埋め込み git コミットは e3bf364 (ビルド開始時の HEAD)。その後の dda438d は build-deb.sh の修正のみでバイナリの動作は同一のため、再ビルドはしていない。インストール済みバイナリは dda438d。`sudo dpkg -i` での実インストールテストはできていない (パスワードなし sudo がないため)。システム既定からの初回コピー動作は単体テストで確認しており、実機での end-to-end 確認は deb のインストール時に行うこと。

## Xvfb デバッグの仕組み (ハーネス + 診断機能) (2026-12-19)

- クリック座標が約 22px 下にずれる件の原因を特定: `xdotool getwindowgeometry` の位置が、真の位置にフレーム分 (左ボーダー + タイトルバー) を加えた値になる (二重計算)。測定値: クライアント真位置 (5,29) に対し xdotool は (10,58) を返す。ウィンドウを移動しても差は常にフレーム分 (5,29) のまま。maim のスクリーンショットと xdotool のクリック座標はルート座標そのもので一致し、描かれるカーソルの先端も真のポインタ位置と一致する (ずれ 1〜4px)。つまりルート座標のクリックにオフセットは不要で、約 22px は `getwindowgeometry` の値をウィンドウ位置として使ったことによるタイトルバー高さ分のずれだった。
- 外部ハーネス `scripts/gui-debug.sh` を追加 (Xvfb + xfwm4 + maim + xdotool)。コマンド: `start [--display :98]` / `run [tvjp の引数...]` / `shot <名前>` / `click <x> <y> [--root|--window]` / `status` / `stop` / `calibrate [--verify]` / `dump [名前]`。状態は `/tmp/tvjp-gui-debug/` (state、shots/、logs/、dumps/)。終了は state ファイルの PID 指定でのみ行い、`pkill -f` は使わない。
- フレームオフセットは `calibrate` が `_NET_FRAME_EXTENTS` (xprop、左・右・上・下 = 5, 5, 29, 5) から動的に測る。環境固有のため値はハードコードしない。取得できない場合は xdotool 位置 − xwininfo 位置の差をフォールバックとし、それも駄目なら 0,0。上書きは `TVJP_GUI_OFFSET="X,Y"` (または `TVJP_GUI_Y_OFFSET`)。ウィンドウ出現直後は WM が `_NET_FRAME_EXTENTS` をまだ設定していないことがある (xprop は `<atom>:  not found.` を返す) ため、最大 5 秒リトライし、数値 4 つでなければ未測定として扱う。`click --window` はクライアント領域相対座標をルート座標に変換する。`calibrate --verify` はスポーツジャンルのラジオボタンをクリックし、デバッグ状態ファイルの `genre_filter` が変わることを確認してから総合に戻す。
- `tvjp --diagnostics` を追加 (`src/diagnostics.rs`): 解決されたパス (Chrome/chromedriver/libtv_player.so/プロファイル/channels.toml)、バックエンドの有無、チャンネル数 (ジャンル別)、設定値、ビルド情報 (バージョン、git コミット、feature) を JSON で出して終了。GUI もチューナーも触らない。`git_commit` は build.rs がビルド時に `git rev-parse --short HEAD` で埋め込む (git がない環境では "unknown")。`player_lib::loaded_path()` と `receiver::rx1seg_path()` を追加。テスト 5 件を追加。
- `TVJP_DEBUG_STATE` を追加: 設定すると GUI が現在の状態 (選択チャンネル、再生状態、fps、ドライバ状態、エラー) を `~/.cache/tvjp/debug-state.json` に約 2 秒ごとに書き出す (一時ファイル + リネームで原子的)。値はパス、または "1"/"true" で既定パス。未設定時は従来通り何も書き出さない。ハーネスはスクリーンショットなしで状態を読める。
- ハーネスのバグ修正 (テスト中に発見): `start --display :98` の引数パースが `--display` 自体を表示名として扱い、表示 `:--display` を作ろうとしていた。`--display :98` / `--display=:98` / 素の `:98` を正しく解釈するようにした。起動失敗時に state ファイルへ不正な DISPLAY を書き込んで後続の `run`/`dump` を汚染していたため、Xvfb の起動確認後にだけ state を書くようにした。`dump` でスクリーンショット失敗時に `die` で全体が中断していたため、shot 失敗時はその部分だけ諦めて残りを集めるようにした。`start` の再利用判定も修正し、既に起動中の表示がある場合は要求と異なってもそれを再利用する (切り替えたい場合は `stop` を先に行う)。
- 一時的な受信失敗 (2026-12-19 03:08、インストール済みバイナリでの最終確認の 1 回目): rx1seg は起動したが 25 秒で TS を出さず、player が `cannot open TS input: Invalid data found when processing input` で失敗し、ch27 は ○同期のまま映像なしになった。直後に単体 rx1seg を 15 秒実行したところ TMCC OK で 726KB の TS を受信し、ハーネスでの再試行では ●ロック・15.0fps 相当でライブ再生できた。原因は特定できていないが、停止直後の再起動時のドングル競合の可能性が高い。私の変更 (診断機能・ハーネス) とは無関係で、同じバイナリでの前後の実行は正常だった。
- ドキュメント: AGENTS.md にデバッグ節を追加 (111 行)。SPEC.md に「デバッグの仕組み (Xvfb ハーネスと診断機能)」節を追加 (ハーネス設計、座標モデルと動的測定の仕組み、`--diagnostics` の出力形式、ライブ状態ファイルの形式)。README.md は変更なし (デバッグ機能は開発者向けのため)。
- 検証: `cargo build --workspace --release` 成功 (バイナリ 42,041,168 バイト)。`cargo test --workspace --release` は 44 passed (tvjp 42 + tv-player 2)、0 failed、5 ignored。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (115.31 秒)。GUI (Xvfb :100、ハーネス経由): `start`/`run`/`shot`/`click`/`status`/`stop`/`calibrate`/`dump` が正しく動作すること、`calibrate --verify` でスポーツへのクリックが genre_filter を変え総合へ復帰すること、`--diagnostics` が正しい JSON を出すこと、TVer 日テレ系・ABEMA SPECIAL・NHK ONE (NHK G) が Chrome でタイルに再生されること (NHK ONE は確認フロー完了後にライブ映像)、ワンセグ ch27 がライブ再生されること (●ロック、15.0fps 相当、音声あり) を確認。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。`make install` 完了 (バイナリ 42,041,168 バイト、libtv_player.so 1,802,672 バイト、インストール済み channels.toml は保持)。


## ABEMA BOATRACE のスポーツ移動 / README・SPEC 分離 / AGENTS.md (2026-12-19)

- ABEMA の BOATRACE チャンネルをスポーツジャンルに移動: `src/refresh.rs` の `genre_name` で「BOATRACE」「ボートレース」を含むチャンネルをスポーツに判定。単体テスト `genre_name_rules` に 2 件追加。`channels.toml` を「チャンネル更新」で再生成し、boatrace が `genre = "スポーツ"` になったことを確認。
- チャンネル更新のバグ修正 (2026-12-19 に発見、既存の不具合): `replace_section` が `# BEGIN <名前>` を `text.find` で探していたため、散文コメント内のマーカー文字列 (`#?channel= IDs (see # BEGIN RCHANNEL-TV below). ...`) に一致し、ヘッダコメントと `# BEGIN RCHANNEL-TV` 行そのものを削除していた。行頭でのみ一致する `find_marker_line` を追加し、回帰テスト `replace_section_ignores_marker_in_prose` を追加。削除されたヘッダコメントとマーカー行は git HEAD から復旧した。修正の過程で残っていた `let e = b + e;` (相対インデックス前提の名残で、絶対インデックスを返す新関数と組み合わせると END マーカーをずらす) を除去した。
- 再生成による `channels.toml` の変化: ABEMA 59ch → 61ch (麻雀2、MOTOR SPORT を追加)。MOTOR SPORT はジャンル判定が「SPORT」ではなく「SPORTS」に一致するため総合のまま (範囲外として変更していない)。YouTube Live ニュース 12ch → 8ch (時間帯による編成の変化)。全体 `[[web]]` 145 → 143。
- `README.md` を `SPEC.md` に移動し、新しい `README.md` はエンドユーザー向けの簡易なものにした: 旧 `README.md` (690 行) の全文を `SPEC.md` として保存し、古い数値を修正 (YouTube ニュース 2026-12-18 は 12ch、全体 143 エントリ、ABEMA 61ch、スポーツに BOATRACE/ボートレースを追加)。新しい `README.md` (195 行) は TVJP とは何か、必要なもの、インストール方法、使い方、トラブルシューティングの要点に絞り、開発者向けの詳細は `SPEC.md` へのリンクに委ねた。ワンセグ表記を維持。
- リポジトリのルートに `AGENTS.md` を追加: 各 `*.md` ファイルの役割分担 (`README.md` = エンドユーザー向け簡易説明、`SPEC.md` = 開発者向け詳細仕様書、`CHANGELOG.md` = 変更履歴・新しい順・過去の記述は書き換えない、`NOTICE.md` = ライセンス通知、`AGENTS.md` = エージェント向け運用マニュアル) を中心に、プロジェクト概要、ビルド・テスト・インストール方法、やってはいけないことを記載。
- マウスカーソル消失: 2026-12-19 時点で再発していないため様子見とする (既知の問題としてはクローズ扱い)。
- 検証: `cargo build --workspace --release` 成功 (バイナリ 41,936,896 バイト)。`cargo test --workspace --release` は 39 passed (tvjp 37 + tv-player 2)、0 failed、5 ignored。録画 ch27 TS ヘッドレス復号は 424 フレーム (audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (112.77 秒)。GUI (Xvfb :98): 起動時に 1seg ch27 が自動再生 (●ロック、15.0fps、音声あり)、スポーツジャンルに BOATRACE を表示、TVer 日テレ系・ABEMA SPECIAL・NHK ONE (NHK G) が Chrome でタイルに再生。終了はいずれもクリーンで chromedriver / Chrome の残存なし。


## tvjp へのリネーム (2026-12-18)

- プロジェクト名・コマンド名を tv-viewer から tvjp に変更。ソフトウェア表示名は「TVJP - Television Viewer for Japanese Programs」(README、--help、ウィンドウタイトル、.desktop の Name)。リポジトリも zeroshiki-muse/tv-viewer から zeroshiki-muse/tvjp にリネーム (GitHub API PATCH /repos。旧 URL はリダイレクトされる)。ローカルの作業ディレクトリも ~/tv-viewer から ~/tvjp に移動。
- 環境変数は TVJP_* にリネームし、旧 TV_VIEWER_* もフォールバックとして読む (TVJP_CHROME / TV_VIEWER_CHROME、TVJP_CHROMEDRIVER / TV_VIEWER_CHROMEDRIVER、TVJP_PLAYER_LIB / TV_VIEWER_PLAYER_LIB、TVJP_FULL_DRM_TEST / TV_VIEWER_FULL_DRM_TEST、TVJP_SERVOSHELL / TV_VIEWER_SERVOSHELL)。既存の設定は壊れない。新変数が読まれることは TVJP_PLAYER_LIB=/nonexistent での --play-file エラーで確認し、旧変数のフォールバックは TV_VIEWER_CHROMEDRIVER での DRM テスト・GUI テストで確認した。
- プロファイル/キャッシュパスは ~/.cache/tvjp/chrome、~/snap/chromium/common/tvjp-chrome、~/.cache/tvjp/cef に変更。ただし旧パス (~/.cache/tv-viewer/chrome 等) が存在し新パスがない場合は旧パスを使い続けるため、NHK ONE のログイン等の Cookie は引き継がれる。libtv_player.so の検索順も新パス (lib/tvjp/) を優先し、旧パス (lib/tv-viewer/) もフォールバックとして探す。GUI テストで Chrome の --user-data-dir が旧プロファイル (~/.cache/tv-viewer/chrome) になっていることを確認した。
- make install はバイナリ tvjp を入れ、互換性のために旧コマンド名 tv-viewer は tvjp へのシンボリックリンクとして残す。旧 .desktop / アイコン / lib/tv-viewer/ はインストール時に削除する。インストール済み channels.toml は保持される。
- 検証: `cargo build --workspace --release` 成功 (バイナリ 41,936,592 バイト)。`cargo test --workspace --release` は 38 passed (tvjp 36 + tv-player 2)、0 failed。録画 ch27 TS ヘッドレス復号は 424 フレーム。DRM 軽量化テスト PASS (105.79 秒)。GUI (Xvfb :98): ウィンドウタイトルが「TVJP - Television Viewer for Japanese Programs」、TVer 日テレ系が Chrome で開始、1seg ch27 がライブ再生 (●ロック)。終了はいずれもクリーンで chromedriver / Chrome / rx1seg の残存なし。


## 既知の問題の修正 (2026-12-18)

- (a) --file モードでファイル再生が EOF した後、SIGTERM/SIGINT で終了しない問題を修正: 再生中でなくても 500 ms ごとに再描画を予約するハートビートを入れ、`logic()` が終了フラグを見続けられるようにした (src/app.rs)。検証: 録画 ch27 TS の --file 再生で EOF 後に SIGTERM を送ると 2 秒で終了 (修正前は 20 秒経っても生き残り、SIGKILL が必要だった)。
- (b) SIGTERM 終了時の chromedriver/Chrome 孤児化: (a) と同じ原因だった。再生停止後 (EOF 後や停止後) は再描画が止まり `logic()` が走らないため、シグナルハンドラが立てた終了フラグが処理されず、Drop による chromedriver 終了に到達しなかった。ハートビートで (a) と同時に修正された。検証: TVer 日テレ系の Web 再生中に SIGTERM を送ると 2 秒で終了し、chromedriver とそのプロセスグループは残存なし。Web 再生中のウィンドウクローズでも終了コード 0、残存なし。
- (c) クリーンな終了時も「chrome: process group … still alive after SIGKILL」の警告が出る問題を修正: 終了パスの `kill_chrome_tree` → `child.kill()` → `child.wait()` の順で、wait による回収前にゾンビ状態の chromedriver を `kill(-pgid, 0)` で「生きている」と判定していたのが原因。`group_alive` を /proc 走査でゾンビを無視する実装に書き換えた (src/chrome.rs)。検証: Web 再生中の SIGTERM 終了とウィンドウクローズ終了で警告が出なくなった (ログは「process group … exited on SIGTERM」)。単体テスト `group_alive_ignores_zombies` を追加。
- (d) ウィンドウを閉じるときに winit が破棄済みの親ウィンドウを参照して panic する問題を修正: `eframe::run_native` を `catch_unwind` で囲み、メッセージに TranslateCoordinates / GetGeometry を含む panic (既知の winit 0.30 の teardown レース) はクリーン終了 (終了コード 0) にし、それ以外は再送出する (src/main.rs)。panic フックも入れ、既知の panic はログに短い 1 行だけ出す (既定のフックの panic ダンプは出ない)。検証: ウィンドウクローズ 13 回すべて終了コード 0 (修正前は 10 回中 10 回が終了コード 101)。
- (e) マウスカーソル消失: 調査したがアプリ側の原因は見つからなかった。ソースにカーソルを隠すコードはない (`set_cursor_icon` / `CursorIcon::None` の使用なし)。Chrome の全画面動画では数秒の無操作後にカーソルを自動で隠す動作があるため、それか Xfce 側の挙動の可能性が高い。Xvfb 下では再現せず、実機デスクトップでの再現確認が必要。修正なし。


## CEF / Servo のコンパイルアウト + chromium-browser フォールバック (2026-12-18)

- 目的: deb パッケージ化の障害になる CEF (ランタイム 1.6 GB) と Servo を既定のビルドから外し、Google Chrome がない環境では chromium-browser を使えるようにする。コードは削除せず、Cargo feature で opt-in にした。
- 項目1 (CEF/Servo のコンパイルアウト): Cargo の feature `cef` / `servo` を追加 (default は空)。`cef = ["dep:cef"]` (cef クレートを optional 化)、`servo = []` (コードのみのゲート)。既定の `cargo build --workspace --release` / `make install` では CEF/Servo はコンパイルされない。`src/web.rs` は常時コンパイルされるが、CEF 部分 (WebBrowser/WebApp/各ハンドラ/`wrap_*` マクロ/`init`/`pump`/`shutdown`/`cef_dir` 等) に `#[cfg(feature = "cef")]` を付け、CEF なしビルドでは `init()` が「CEF is disabled in this build」とエラーを返すスタブ、`cef_subprocess_main()` は false を返す。UA 解決 (`resolve_user_agent`)・`parse_manifest_version`・`resample_interleave`・EVENTFLAG_* 定数・テストは常時コンパイルのまま (CEF なしビルドでは未使用のため `#[allow(dead_code)]`)。`mod servo` は main.rs で `#[cfg(feature = "servo")]`、app.rs の CEF/Servo 側は `*_inner` 関数への振り分け + フィールドの cfg 化。`channels.toml` で `backend = "cef"` / `"servo"` を指定したチャンネルを CEF/Servo なしビルドで選ぶと「このビルドではCEF/Servoは無効化されています（--features cef/servo で有効化）」とステータス行に表示する。backend 未指定時の既定は CEF ありビルドでは "cef"、CEF なしビルドでは "selenium-chrome" (`src/config.rs` の `default_backend()`)。`make install` は FEATURES に cef を含む場合のみ CEF ランタイムをインストールする (`install: build check $(if $(findstring cef,$(FEATURES)),install-cef)`)。既存のインストール済み CEF ランタイム (~/.local/share/cef など) は削除していない。README に feature opt-in と既定 selenium-chrome のみであることを明記した。
- 項目2 (chromium-browser フォールバック): ブラウザ探索順は `TV_VIEWER_CHROME` → `/opt/google/chrome/chrome` → `chromium-browser` (PATH) → `/snap/bin/chromium` (`src/chrome.rs` の `browser_binary()` / `BrowserKind::{Chrome, Chromium}` / `BrowserBinary`)。chromedriver もブラウザに合わせる: Chromium では snap のスタブ (`/usr/bin/chromedriver`) を優先し、次に `/snap/bin/chromium.chromedriver`、PATH の順。Google Chrome では従来通り `TV_VIEWER_CHROMEDRIVER` → `~/.local/bin/chromedriver` → PATH (snap スタブは除外)。Chromium のプロファイルは `~/snap/chromium/common/tv-viewer-chrome` (snap からは実 `~/.cache` に書けないため。`~/.cache/tv-viewer/chrome` を指定するとセッション作成が HTTP 500 で失敗する。2026-12-18 に確認)。Chromium には Widevine CDM がないため DRM (TVer / ABEMA / NHK ONE) は再生できない: チャンネル開始時にステータス行に「Chromium: … — DRMコンテンツは再生できません（Widevineなし）」と表示し、ログに警告を出す。タイルの「Chromeで再生中」表示も Chromium では「Chromiumで再生中」になる (`browser_name()`)。`--version` のパースは Chromium の "Chromium 159.0.8154.58 snap" 形式にも対応。探索順・chromedriver 選択の単体テストを追加 (`browser_binary_search_order`、`chromedriver_search_by_browser_kind`、既存の `chrome_binary_is_hardcoded` 等を置き換え)。
- 検証 (既定ビルド): `cargo build --workspace --release` 成功。バイナリ 41,941,504 バイト、`ldd` で libcef.so なし (libav* もなし)。警告は既存の 2件のみ (`click_video` / `ClickVideo`、テストからのみ使用)。`cargo test --workspace --release` は 37 passed (tv-viewer 35 + tv-player 2)、0 failed、5 ignored。9件の servo テストは `mod servo` ごとコンパイルアウトされるため既定では走らない (feature ビルドでは走る)。録画 ch27 TS ヘッドレス復号は 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)、終了コード 0。DRM 軽量化テスト PASS (111.83 秒; 最初の試行は DISPLAY 未設定で Chrome が起動せず失敗したが、Xvfb :98 下での再試行で PASS)。GUI (Xvfb :98): Google Chrome で TVer 日テレ系は driver played=true / soundOn=true / fullscreen=true (css-container; 22:44 JST 時点の配信映像は日テレNEWS24 の静止スレート)、ABEMA NEWS 再生中、NHK ONE はトップページのライブ映像が再生中 (10:40 のニュース映像)。録画 ch27 TS の --file GUI 再生は 15.0fps・音声あり・NHK携帯G・東京で EOF まで再生。Chromium フォールバック (TV_VIEWER_CHROME=/usr/bin/chromium-browser): Twitch がタイルで再生中 (全画面表示オーバーレイあり)、ステータス行は「Chromium: twitch Twitch (タイルに表示) — DRMコンテンツは再生できません（Widevineなし）」。TVer 日テレ系は Chromium でページが開き、同様の DRM メッセージ付きステータスになる (DRM のため映像は再生されない)。いずれの GUI テスト後も chromedriver / Chrome の残存なし。
- 検証 (feature ビルド): `cargo test --workspace --release --features cef,servo` は 45 passed (tv-viewer 43 + tv-player 2)、0 failed、6 ignored。`cargo build --workspace --release --features cef,servo` のバイナリは 42,105,984 バイト、`ldd` で libcef.so あり。feature ビルドの警告 4件は既存のもの (WebBrowser::close / audio_packets 未使用、click_video / ClickVideo、xwin テストの `let mut` — HEAD 7824781 時点のコードと同一のため新規ではない)。
- 既知の問題 (今回の範囲外): (a) --file モードでファイル再生が EOF した後、SIGTERM/SIGINT で終了しない。終了フラグは `logic()` でしか見ておらず、再生終了後は再描画が止まるためフラグが処理されない。既存の動作 (今回の変更はシグナル処理・再生ループに触れていない)。該当プロセスは SIGKILL で終了させ、残存なし。(b) SIGTERM 終了時の chromedriver/Chrome 孤児化は従来通り別途調査 (CHANGELOG の既知の問題を参照)。(c) クリーンな終了時も「chrome: process group … still alive after SIGKILL」の警告が出ることがあるが、プロセスは消えている (wait の競合、既存)。

## 1seg 再生部の動的分離 libtv_player.so (2026-12-18)

- 目的: FFmpeg / rx1seg がない環境でも tv-viewer が起動し、Web チャンネルを視聴できるようにする (deb パッケージ化の準備。deb 自体の作成は別途)。
- 分離 (player/ クレート + src/player_lib.rs + src/player.rs 縮小): FFmpeg に依存するコード (TS 分離・H.264/AAC 復号・リサンプル・スケール・VA-API・arib SI 処理) を別クレート `player/` (tv-player 0.1.0) に切り出し、cdylib `libtv_player.so` としてビルド。メインバイナリは libav* を直接リンクせず (ldd で確認: 0件)、1seg 視聴開始時に libloading (dlopen) で読み込む。C ABI は `tv_player_abi_version` (=1) / `tv_player_start` / `tv_player_stop` / `tv_player_stats` / `tv_save_png`。コールバック (7関数ポインタ) と統計構造体 (4×u64) は `#[repr(C)]` で両側でサイズを表明するテストあり。パニックは境界を越えない (catch_unwind)。`cargo build --release` だけでは cdylib がビルドされない (ルートがパッケージ兼ワークスペースルートのため素の cargo build は tv-viewer だけをビルドする) ため、Makefile の build は `cargo build --workspace --release` にした。
- 読み込み: `TV_VIEWER_PLAYER_LIB` (指定時はフォールバックなし) → 実行ファイルの隣 → `<exe-dir>/../lib/tv-viewer/` → `/usr/lib/tv-viewer/` → `/usr/local/lib/tv-viewer/`。ABI バージョンを確認し、合わなければ読み込まない。`make install` は `$(PREFIX)/lib/tv-viewer/libtv_player.so` にインストールする。
- FFmpeg 不在時の動作: 起動する。地デジ欄に「(FFmpegなしのため利用不可)」、1seg 選択時はステータス行に「1segを利用できません (FFmpegが見つかりません)。Webチャンネルは利用できます。」を表示し、クラッシュしない。ヘッドレス `--play-file` では「1segを利用できません: ... dlopen ...」のエラーを出して終了する。VA-API も FFmpeg 経由のため利用できない。
- rx1seg 不在時の動作: 起動する。地デジ欄に「(rx1segなしのため利用不可)」、1seg 選択時は「受信開始に失敗: rx1segが見つかりません。gr-isdbt-jpをインストールするか、ISDBT_RX1SEGを設定してください。Webチャンネルは利用できます。」を表示し、クラッシュしない。rx1seg の検索順は従来通り (ISDBT_RX1SEG → PATH → 実行ファイル相対 → カレント相対)。`rx1seg_available()` で事前に判定し、見つからない場合は受信を開始しない (チューナーを使わない)。
- 検証 (Xvfb :98/:99): cargo test --workspace --release 44 passed (tv-player 2 + tv-viewer 42)、0 failed、6 ignored (既存の ignore 付き統合テスト)。録画 ch27 TS ヘッドレス復号 424 フレーム (packets=1108、audio 663、NHK携帯G・東京)。DRM 軽量化テスト PASS (101.32 秒)。GUI (FFmpeg あり): 1seg ch27 ライブ 15.0fps (●ロック)、TVer 日テレ系再生 (driver played=true, fullscreen=true)。GUI (FFmpeg なし: TV_VIEWER_PLAYER_LIB=/nonexistent): 起動し TVer 再生、地デジ欄に利用不可表示、ch27 選択でステータス行に日本語メッセージ、クラッシュなし。GUI (rx1seg なし: バイナリを別ディレクトリにコピーし PATH から /usr/bin を外して実行): 起動し TVer 再生、地デジ欄に利用不可表示、ch27 選択で「rx1segが見つかりません」表示、クラッシュなし、rx1seg プロセスは起動しない。いずれも通常のウィンドウクローズで終了し、chromedriver / Chrome の残存なし。
- 既知の問題 (今回の範囲外、別途調査): SIGTERM でメインバイナリを終了させた場合、終了処理 (Drop による chromedriver 終了) が走らず chromedriver + Chrome が孤児として残ることを 2026-12-18 のテストで 2回再現確認した。ウィンドウを閉じる通常の終了ではクリーンアップされ、残存はない。孤児修正 (13cd0f6) の検証では SIGTERM がカバーされているとされていたが、今回の再現では再現しなかったため、別途調査が必要 (注: この分離では終了パスに触れていない)。

## 孤児プロセス問題の修正 (2026-12-18)

- 症状: tv-viewer を終了しても、tv-viewer が起動した chromedriver と
  Chrome が孤児として残ることがあった (2026-12-15 18:08 JST に
  chromedriver PID 465654 + Chrome PID 465663 (abema-anime 表示) が
  残存。その後の作業でも孤児 chromedriver が数回残った)。
- 原因 (2026-12-18 の再現で確認): (a) chromedriver の終了
  (`child.kill()`) は chromedriver 自体しか終了せず、chromedriver が
  起動した Chrome とその子プロセスは残る。(b) セッション終了
  (`quit()`) は応答のないドライバに対して無期限に止まることがある:
  thirtyfour 0.38.3 の `SessionHandle::quit()` はタイムアウトで
  WebDriver がドロップされると、Drop の SyncDrop フォールバックが
  DELETE /session を新しいランタイムで再発行し、タイムアウトなしで
  join するため、止まった chromedriver に対して tv-viewer が 2 分以上
  終了しなかった (chromedriver を SIGSTOP してウィンドウを閉じた再現
  で確認。SIGCONT すると終了し、chromedriver は kill されたが Chrome
  本体は孤児として残った)。
- 修正 (src/chrome.rs、src/main.rs、src/app.rs、Cargo.toml に libc 追加):
  (1) chromedriver を専用のプロセスグループのリーダーとして起動
  (`.process_group(0)`; chromedriver の PID がグループ ID になる)。
  (2) 終了時は `quit()` を分離タスクで実行し 10 秒で打ち切ってから、
  プロセスグループ全体に SIGTERM (2 秒猶予後に SIGKILL) を送り、さら
  に子孫プロセスの掃引を行う (`kill_chrome_tree`)。分離が必須なのは、
  直接 await した `quit()` のタイムアウトではドロップ時に上記の
  SyncDrop フォールバックが走って止まるため。(3) セッション再起動
  (UA 変更) 時は、chromedriver は生かしたまま旧セッションの子孫だけ
  を終了する (`kill_descendants`)。(4) SIGTERM/SIGINT/SIGHUP では
  フラグを立て、GUI の次フレームでビューポートを閉じて通常の終了処理
  (Drop) に進む。対象の特定は PID とプロセスツリー/プロセスグループ
  のみで行い、ユーザーが自分で開いた Chrome (別グループ・別ツリー)
  には決して手を出さない。
- 検証 (Xvfb :98、新バイナリ): cargo test 39 passed (既存 37 + 新規
  2: プロセスグループ終了がツリー全体を終了すること、子孫列挙が推移
  的に子を集めること)、録画 ch27 TS ヘッドレス復号 424 フレーム、
  DRM 軽量化テスト PASS (105.88 秒)。GUI: NHK ONE → Rチャンネル
  (UA 変更によるセッション再起動) で旧 Chrome 終了・chromedriver 再
  利用・新 Chrome は同一グループ、Web → 1seg (ch27) で chromedriver
  + Chrome 全滅・1seg 15.0fps 再生、1seg → NHK ONE で新 chromedriver
  + Chrome 起動、通常終了は約 5 秒で chromedriver/Chrome の残存なし。
  別プロファイルで起動したユーザー Chrome は全ての操作の後も生存。
  chromedriver を SIGSTOP した状態でウィンドウを閉じた場合も約 14 秒
  で終了し、残存なし (修正前は 2 分以上終了しなかった)。
- 既知の残存問題: ウィンドウを閉じるときに winit が破棄済みの親ウィ
  ンドウを参照して panic することがある (`TranslateCoordinates` の
  BadWindow)。Drop 経由で終了処理は進み、プロセスは終了する (終了
  コード 101)。SIGKILL では終了処理が走らないため、その場合の孤児は
  手動での終了が必要。

## Web チャンネル切り替え時の Chrome ウィンドウ隠れ修正 (2026-12-18)

- 症状 (前回見つかった未修正の問題): Web チャンネルを切り替えると、
  再利用される Chrome ウィンドウが tv-viewer の下に隠れることがある
  (Xvfb で 1 回確認。KBC NEWS → NHK ONE で Chrome が見えなくなり、
  1seg 映像が表示され続けた。Chrome 自体は NHK ONE ページを開いて
  おり、IsViewable・フォーカスあり・WM_TRANSIENT_FOR は正しい親を
  指しているのに、apply_follow の raise が効いていない)。
- 再現の試み (今回): GUI クリックで KBC NEWS ↔ NHK ONE を 6 回
  (うち連続切り替え 1 回)、ABEMA SPECIAL 2 → NHK ONE、さらに旧
  Chrome プロセスを SIGSTOP で止めてセッション再起動を遅らせた場合
  も試したが、いずれも再現しなかった (旧 Chrome は quit 時に
  chromedriver が終了させており、discovery は毎回正しい新ウィンドウ
  を見つけた)。再現しなかったため、以下の修正は原因として考えられ
  る故障モードを潰す堅牢化であり、再現による直接の検証ではない。
- 原因として考えられる故障モードと修正 (src/chrome.rs、src/xwin.rs):
  (a) セッション再起動 (UA 変更) 時、旧ブラウザプロセスがまだ終了
  していない間に discovery が走ると、chromedriver の子プロセスの
  先頭 (旧ブラウザ) のウィンドウを拾ってしまい、新ウィンドウは二度
  と discovery されない (chrome_win が設定済みだと discovery は
  no-op)。修正: find_chrome_window は子プロセスを起動時刻の新しい
  順に試す (process_start_time、/proc/<pid>/stat field 22)。
  (b) 一度でも古い (死んだ) ウィンドウを追跡すると、apply_follow
  の X 要求は黙って失敗し続け、raise が二度と効かず、新ウィンドウ
  は親の下に残り続ける。修正: apply_follow は先頭で map_state
  (GetWindowAttributes) により追跡中ウィンドウの生死を確認し、死ん
  でいれば forget して次の tick で再 discovery する。
  (c) ナビゲーション前の raise がページ読み込み後に無効になる可能
  性への対処: Navigate ハンドラで goto 完了後に discover +
  apply_follow をもう一度行う。
- 検証: cargo build OK、cargo test 37 passed / 0 failed (新規
  process_start_time_self を含む)、録画 ch27 TS ヘッドレス復号 424
  フレーム、DRM 軽量化テスト PASS、GUI で KBC NEWS ↔ NHK ONE /
  ABEMA SPECIAL 2 → NHK ONE の切り替えを複数回行い Chrome が毎回
  タイル上に表示されることを確認。make install 済み。インストール済
  み channels.toml は repo 版 (YouTube ニュース 12ch) に更新済み
  (バックアップ channels.toml.bak-20261218-2)。

## NHK 自動再生の修正 (ポスタークリック)、YouTube Live ニュース抽出の修正 (2026-12-18)

- NHK ONE (NHK G / NHK E) の自動再生: 動画はポスター (オーバーレイ)
  に覆われており、<video> 要素への WebDriver クリックは「click
  intercepted」で失敗し、プレイヤーが起動しなかった (blob URL も付か
  ず readyState 0 のまま)。修正: 動画中心への実マウスクリック
  (drv_click_video_center) を追加し、ドライバの再生ステップで使うよ
  うにした。中心の最前面の要素 (NHK ではポスター) がクリックを受け、
  プレイヤーが起動して MSE 経由でストリームを読み込む。マウスは
  TVer と同じく左下隅の安全な経路を経由する。検証: ドライバの経路
  (実マウスクリック) で NHK G・NHK E ともログインなしで再生され、
  全画面化もできた (2026-12-18 16:32、tv-viewer の実プロファイル、
  G は readyState 4・currentTime 19.4、E は readyState 4・
  currentTime 11.0、fullscreen=true)。なお、JS の el.click() だけの
  プローブでは 15:55 / 16:05 / 16:20 / 16:24 に再生されなかったが、
  ドライバの実マウスクリックでは同じ時間帯 (16:32) に再生されたた
  め、JS クリックは NHK のプレイヤーを確実には起動できない (信頼で
  きるユーザージェスチャが必要らしい) というプローブ側の問題で、
  NHK が再生できないという証拠ではない。NHK G のニュース番組
  (ニュースーン、15:10–16:00) では、暗号化 (cenc) セグメントと
  Widevine ライセンス要求は行われるがデータが復号されず再生されな
  かった (ライセンスが下りない)。tv-viewer の Chrome プロファイル
  はログインしていない (「ログイン」ボタン表示、「ログアウト」なし)
  ため、ライセンスが必要な番組の再生にはログインが必要 (利用者の作
  業)。全画面化: NHK の全画面ボタンは aria-label・title を持たず、
  見える文字だけが「全画面表示」であるため、ドライバの aria-label
  セレクタは一致しない。CSS コンテナ充填のフォールバックで全画面化
  できている (上記の通り G・E とも fullscreen=true を確認)。ただ
  し autoplay テスト (使い捨てプロファイル、16:18) では G が再生さ
  れても fullscreen=false になったことがあり、プロファイルによる差
  は未解明 (tv-viewer が使う実プロファイルでは fullscreen=true を確
  認済み)。
- YouTube Live ニュースのチャンネル数が少ない問題: 2026-12-18 の更
  新で 3ch しか取れなかった原因は2つ。(1) シェルフのタイトルをク
  リックするセレクタが間違っていた。タイトルは <span id="title">
  で、それを囲む <a> に id/class がないため、旧セレクタ (`a#title,
  a.title, #title a`) は一致せず、クリックは無音で失敗していた。
  フォールバックでシェルフに表示される 3 件だけが取れていた。
  修正: #title の closest('a') をクリックする。(2) クリック直後は
  URL だけが ?ss= に変わり、内容の差し替えは約1秒遅れる。そのまま
  取得するとライブタブの混ざったチャンネル (ゲーム・音楽・ボート
  レース等) が混じる。修正: シェルフが消えてフィルタ済みグリッド
  (ニュースのみ) になるまで待ってから取得する。さらにフィルタ済み
  リストは仮想スクロールのため、下へスクロールしながら重複除去して
  蓄積し、新しいチャンネルが出なくなるまで続ける。結果: 2026-12-18
  の更新で 12ch (福岡・佐賀 KBC NEWS、THE PAGE、テレ東BIZ ダイジェ
  スト、TBS NEWS DIG Powered by JNN、ANNnewsCH、ウェザーニュース、
  日テレNEWS、RKB毎日放送NEWS、時事通信映像センター、FNNプライムオ
  ンライン、MBS NEWS、NHK WORLD-JAPAN)。`?ss=` はハードコードして
  いない (ページのリンクから読む)。
- YouTube チャンネル slug の修正: 日本語の @ハンドルは
  `/@%E6%99%82...` とパーセントエンコードされて来るため、旧 slug 化
  では %-16進の長い id になっていた。修正: 先にパーセントデコード
  し、ASCII が全くない場合は短い安定 id (`x` + 先頭10桁の16進) にす
  る (時事通信映像センター → youtube-news-xe69982e4ba)。単体テスト
  を追加。ライブテスト refresh_youtube_news_live (ignored) を追加。
- channels.toml の修復: 2026-12-18 15:06 のチャンネル更新で失われて
  いたヘッダコメントと `# BEGIN RCHANNEL-TV` マーカーを HEAD から復
  旧した (マーカー無しでは次回の Rチャンネル更新が失敗する)。
  YOUTUBE-NEWS セクションを上記 12ch に更新。ABEMA の編成変更
  (麻雀2 が消え BOATRACE が復活) も同ファイルに反映されている
  (15:06 の更新分)。

## TVer 設定メニュー、NHK 自動再生、YouTube Live URL・ニュース展開 (2026-12-18)

- TVer で設定メニューが開く問題: ドライバが動画上にホバーする際、
  マウスの直線移動がコントロールバーの右端にある設定 (画質) ボタンを
  横切り、設定メニューが開いていた。修正: ホバーはまず動画の左下隅
  (安全な経路) を経由してから中心・下端へ移動する
  (drv_hover_video_safe_entry)。設定メニューが開いていたら閉じる
  チェック (SETTINGS_MENU_OPEN_JS + Escape) も追加。検証: TVer
  ライブのドライブ中 120 秒間のポーリングで設定メニューは一度も
  開かなかった (aria-expanded / role=menu / 画質オプションで判定)。
- NHK ONE (NHK G / NHK E) の自動再生: ページには最初 <video> が無
  く、「ご利用にあたって」の確認をしないと動画が出ない。ドライバに
  確認フローを追加 (confirm_nhk_usage): 「ご利用にあたって」を確認す
  る → サービスの利用を開始する → 内容について確認しました にチェッ
  ク (用途は既定の世帯(個人)で) → サービスの利用を開始する をもう一
  度押す。これで <video> が現れる (960x540)。ただし、ログインなしで
  はストリームが読み込まれない (readyState 0、currentTime 0、画面は
  静止画のまま) ため、実際の再生にはログインが必要 (利用者の作業)。
  アカウント登録のお願いモーダルが動画の上に表示される。
- YouTube Live の URL 修正: https://www.youtube.com/feed/live (空の
  応答) から
  https://www.youtube.com/channel/UC4R8DWoMoI7CAwX8_LjQHig/livetab
  (チャンネルのライブタブ) に変更。ライブ配信の一覧が表示されること
  を確認。
- YouTube Live ニュースのチャンネル別展開: 「チャンネル更新」でライ
  ブタブを開き、「ライブ配信中 - ニュース」シェルフのタイトルをク
  リックして、ライブ中のニュースチャンネルをチャンネルごとにエント
  リ化する (refresh_youtube_news、YOUTUBE-NEWS セクション)。エント
  リ URL はライブ動画の watch ページ。2026-12-18 の更新で 3ch
  (日テレNEWS、TBS NEWS DIG Powered by JNN、ウェザーニュース)。
  朝は 5ch あったため、時間帯で変わる (更新ボタンで再取得)。旧
  YouTube Live ニュースのハブエントリは削除。

## 自動再生 + ウィンドウ内全画面の作り直し (プレイヤーのボタンを使う) (2026-12-18)

- 2026-12-17 の実装 (AUTOPLAY_JS で動画要素に直接 play() し、動画だけ
  を CSS で広げる) が各サービスでうまく動かなかったため、プレイヤーの
  ボタンを使う方法に作り直した (src/chrome.rs、drive_player)。再生は
  プレイヤーの再生ボタンを WebDriver のクリックで押す (信頼できる
  ユーザー操作なので音声付き再生ができる)。ボタンは動画にマウスを
  ホバーしないと表示されないことがあるため、クリック前に必ず動画上に
  マウスを移動させる (中心と下端の 2 回。同じ位置への移動では mousemove
  が発生しないため)。ボタンが無い場合は動画自体のクリック、それでも
  ダメならミュート再生 + ミュート解除 (フォールバック)。
- 旧実装の失敗 (調査で確認): 動画だけを CSS で広げるとプレイヤーの
  コントロールが動画の裏に残り、ABEMA のミュート解除オーバーレイが
  押せなくなる。TVer の play() は AbortError になる (プレイヤー経由で
  ないと再生が始まらない)。Rチャンネルは数秒で止まる。サイトのヘッダ
  が重ね順で上に来て、動画の上にヘッダが表示される (z-index 最大でも
  ダメ)。Twitch のミュートボタンはホバーしないと DOM に無い。
- 全画面はウィンドウ内: プレイヤーの全画面化ボタンを押す。ボタンが
  モニター全体の全画面 (Fullscreen API) を呼ぶ場合 (Twitch) はそれを
  抜けて、プレイヤーのコンテナを CSS でウィンドウいっぱいに広げる
  (video + コントロールが一緒に来る)。コンテナは `<body>` の直接の子
  に移動する (ページの中だとサイトのヘッダが重ね順で上に来るため。
  移動後に動画が止まらず、React が戻さないことを Twitch で確認)。
  ポーラーはページの寿命いっぱい動き、広げ直しとコンテナの移動し直し
  をする。TVer は全画面ボタンが無いので CSS で広げる。TBS FREE の
  全画面ボタンはホバーしても WebDriver から操作できないため CSS で
  広げる。ABEMA はモーダルを閉じれば元からウィンドウいっぱい。
- サービスごとのボタン: Rチャンネルは自動再生 (再生ボタンは無い。
  「次へ」でログインプロンプトを閉じる。全画面ボタンは次へ + ミュート
  解除の後に出る)。TVer は `button[aria-label="再生"]` (ポスター全体
  がボタン)、サイドバーは「メニューを閉じる」。ABEMA は自動再生
  (アンケート回答でプレイヤーが作り直されるため、動画にデータが来る
  まで待ってから操作し、再生開始を最大 60 秒待つ。その間に play() を
  定期的に再試行する。アンケート無しなら 9 秒ほどで再生が始まる)。
  TBS FREE は `button[aria-label="Play Video"]`。Twitch は自動再生、
  サイドバーは「サイドナビを折りたたむ」、ミュート解除は
  `button[aria-label*="ミュート"]` (ラベルは状態で変わる。ミュート時
  は「ミュート解除（m）」。JS で muted=false にしてもプレイヤーが
  戻すため、ボタンで解除するしかない)。
- モーダル類: 閉じるボタン (閉じる / あとで) は早い段階と遅い段階の
  2 回試みる。ABEMA のウェルカムモーダルは再生を止めるため、ポーラー
  が「あとで」を押して閉じる (起動中のみ)。Rチャンネルのキャンペーン
  モーダルは Escape では閉じず、中身が別オリジンの iframe でトップ
  文書から閉じるボタンが押せないため、オーバーレイのノードを除去する
  (ポーラーでも除去する。動画は untouched)。最後に Escape も押す。
- ミュート解除・サイドバー・全画面のクリックは、ホバー直後に行う
  (間に eval を挟まない。ホバー専用コントロールは eval の間に隠れて
  しまう)。再生ボタンのクリックもホバーしてから。
- テスト: 単体テスト 35 通過、録画 ch27 TS のヘッドレス復号 424
  フレーム、DRM 軽量化テスト PASS (63.57 秒)、`chrome_autoplay_services`
  PASS (226.79 秒。Rチャンネル、TVer、ABEMA NEWS、TBS FREE、Twitch
  の 5 サービス全てで再生＋全画面。YouTube Live ハブ、ニコニコ生放送
  一覧、NHK ONE (ログイン壁) は動画が無いため報告のみ)。GUI テスト
  (Xvfb) でも 5 サービス全てで動画がタイルいっぱいに再生することを
  スクリーンショットで確認。Twitch は音声あり (soundOn=true) を確認。
  ABEMA は GUI では再生開始まで 2 分ほどかかることがあり、ドライバの
  報告が played=false になることがある (映像自体はタイルいっぱいに再生
  される。ウェルカムモーダル / アンケートが再生を止めているのが原因。
  autoplay テストでは PASS)。ABEMA のチュートリアルオーバーレイ
  は残ることがある (映像の上に表示されるが、再生は止めない)。
- 全画面の判定は大きさだけでなく位置も見る。Rチャンネルの動画は
  960x540 でビューポート (960x470) より大きいのに、サイトヘッダの下
  (viewport y=155) にあることがあり、大きさだけの判定では「全画面」
  と誤判定していた。rect がビューポートの左上から始まることも条件に
  した。ホバー位置もビューポート内に収める (はみ出すと移動が
  「Unable to scroll the element into the viewport」で失敗する)。


時系列で、新しいものが上に来る。現在の使い方は `README.md` を参照。

## 自動再生 + ウィンドウ内全画面 (2026-12-17)

- Web チャンネルに切り替えると動画が自動再生し、ウィンドウ内で全画面
  になるようにした (src/chrome.rs、AUTOPLAY_JS)。チャンネル切替
  (navigate_with_click) のときにドライバが JavaScript を仕込む。動画
  要素 (一番大きいもの) があればミュートで play() し、再生が確認でき
  たらミュートを解除する。既に自動再生するサービスには何もしない。
  1seg は対象外 (既に自動再生している)。
- 全画面はウィンドウ内 (CSS: position:fixed、100vw / 100vh、
  object-fit:contain、黒背景)。Chrome ウィンドウ自体は通常のウィンドウ
  のままタイルに追従する。Fullscreen API (モニター全体) は使わない。
  動画の祖先の transform / filter / contain を解除する (Twitch の
  カルーセルが transform: matrix(...) を持ち、fixed 配置の基準が
  ビューポートではなくカルーセルになっていたため、動画がウィンドウ
  いっぱいに広がらなかった。原因を DOM 調査で特定し、修正後に rect
  が 1280x720 ちょうどになることを確認)。`fullscreen` の判定は rect
  (実際にウィンドウを覆っているか) にした。ポーラーはページの寿命
  いっぱい動き、動画の差し替えや transform の再適用にも追従する。
- Rチャンネルは動画が数秒で止まる問題があった。ページが起動直後に
  動画を止め、再生位置がライブエッジから ~20 秒遅れて固まる (play()
  だけでは再開しない。動画クリック、再生ボタン (aria-label="再生")
  の WebDriver / JS クリックでも再開しない)。対策: ユーザー操作が
  無ければ起動後 30 秒以内・最大 3 回まで再開を試み、ライブ配信では
  バッファ末端 (ライブエッジ) にシークしてから再生する。seekable.end
  (Infinity、ここでは 2^32) にシークすると動画がその位置で止まるため
  使わず、buffered.end を使う。ユーザーによる一時停止は currentTime
  が止まるのではなく操作の有無で判定する (クリック / キー / タッチを
  監視し、操作後の停止は再開しない)。
- TVer ライブは番組が同時配信される時間帯のみ動画がある。動画が無い
  時間帯はポスターだけで <video> も再生ボタンも DOM になく、JS クリック
  や WebDriver クリックでもプレイヤーは出ない (ntv / cx / tbs で確認)。
  動画がある時間帯は自動再生＋全画面が働く。テストでは TVer は報告のみ。
- テスト: `chrome_autoplay_services` (各サービス 1 チャンネル) を追加。
  Rチャンネル、ABEMA NEWS、TBS FREE、Twitch で再生＋全画面を確認
  (240.58 秒で PASS)。TVer ライブは動画がある時間帯に再生＋全画面を
  確認。YouTube Live ハブ、ニコニコ生放送一覧、NHK ONE (ログイン壁)
  は動画が無いため報告のみ。単体テスト 35 通過、録画 ch27 TS の
  ヘッドレス復号 424 フレーム、DRM 軽量化テスト PASS。
- README のエントリ数を 135 から 134 に修正 (Rチャンネル トップページ
  エントリ削除の反映漏れ)。

## Rチャンネル トップページエントリの削除 (2026-12-17)

- Rチャンネル TV のトップページ (https://channel.rakuten.co.jp/)
  へのエントリを削除した (channels.toml、src/refresh.rs、README.md)。
  チャンネル別エントリが 58ch (全年齢 53ch + 年齢制限 5ch) 揃った
  ため、トップページへのボタンは不要になった。チャンネル更新の
  内部処理 (TV ページを開いてタイル数を数える) はそのまま。

## ジャンル再編: 11ジャンル + 地域順にアジア・英語 (2026-12-17)

- ジャンルを 16 個から 11 個に再編した (src/config.rs、src/refresh.rs、
  channels.toml)。映画はドラマに、バラエティは情報に、キッズはアニメに、
  ゲームは趣味に統合し、情報／ワイドショーは情報に、
  ドキュメンタリー／教養は教養に、趣味／教育は趣味に改名した。
  ABEMA の CM チャンネルは「その他」から情報に移し、「その他」
  ジャンルはなくした。ABEMA の「麻雀」「将棋」は趣味に、
  「釣り」はスポーツから趣味に振り替えた。Rチャンネル TV の
  genreId 対応も更新 (3 情報、6 情報、7 ドラマ、9 教養、11 趣味、
  13 アニメ)。現在のジャンルは総合、ニュース、スポーツ、情報、
  ドラマ、音楽、アニメ、教養、趣味、VTuber、年齢制限。
- ジャンル内での並び順 (地域順) を国内 → 海外 → アジア → 韓国 →
  中国 → 英語にした (src/app.rs)。「アジア」を含むチャンネル
  (「アジアドラマ」) は海外の後・韓国の前、「英語」を含むチャンネル
  (「[英語]ユーロニュース」など 3ch) は中国の後で最後。地域順の
  テストを更新し、テスト 34 通過。

## Rチャンネル切替のフリーズ修正 + 全年齢チャンネル追加 (2026-12-17)

- Rチャンネル系に切り替えると Chrome のリモート操作が止まる問題を修正
  (src/chrome.rs)。原因: ページ load 戦略が normal (全 load イベント
  待ち) で、Rチャンネルの React アプリ + 動画ストリームは load イベント
  を 45 秒以上発火させないため、goto() がドライバスレッドを 45 秒
  タイムアウトいっぱいまで塞ぎ、その間は画面追従もチャンネル切替も
  止まっていた (実測: tick の空白 46.0 秒)。修正: pageLoadStrategy を
  eager (DOMContentLoaded) にした。切替は約 2〜3 秒で完了し、追従と次
  の切替もすぐ動くことを GUI テストで確認 (Rチャンネル 2 秒、
  日テレNEWSセレクト `?channel=101` へ 3 秒)。README には以前から
  「load イベントが 45 秒でタイムアウトすることがある」と記録されていた。
- チャンネル更新で Rチャンネル TV の全年齢チャンネル (53ch) を追加
  (src/refresh.rs、channels.toml)。TV ページが読み込むバックエンド API
  (https://backendapi.channel.rakuten.co.jp/platform/content/channels?platform=WEB)
  から取得し、API の genreId でジャンルを決める (1 ニュース 10ch、
  2 スポーツ 8ch、3 情報／ワイドショー 6ch、4 ドラマ 1ch、5 音楽 5ch、
  6 バラエティ 2ch、7 映画 3ch、8 アニメ 6ch、9 ドキュメンタリー／教養
  2ch、11 趣味／教育 9ch、13 キッズ 1ch; 不明は総合)。エントリは
  `rchannel-<id>`、URL は各チャンネルの正規リンク
  `https://channel.rakuten.co.jp/tv?channel=<id>`。年齢制限 5ch
  (`rchannel-age-<id>`) は変更なし。チャンネル名は API のものを
  そのまま使う (「日テレNEWSセレクト グルメや生活情報、ニュース解説満載！」
  のようにタグラインを含む名前が 1 件ある)。テスト
  `rchannel_genre_mapping`、`rchannel_all_ages_entries_cases` を追加
  (34 テスト通過)。
- 上記の実装中に見つかった 2 件の不具合も修正 (src/refresh.rs)。
  (1) バックエンド API の取得が ureq で失敗した ("failed to parse
  header value"): プロジェクト User-Agent に非 ASCII (「Rチャンネル」)
  が含まれていたため、ASCII のみ ("R-channel") にした。
  (2) 生成した channels.toml がパースできず再読み込みに失敗した:
  チャンネル名 (rchannel-129「スカイA　サプリ」) に全角スペース
  U+3000 が含まれ、Rust の Debug 書式 (`{title:?}`) が `\u{3000}` と
  出力するが、これは TOML では無効なエスケープ。非 ASCII をリテラル
  で出し、`"`・`\`・制御文字だけを逃がす `toml_str()` を追加し、
  Rチャンネル entry 名に使うようにした。

## 4件のフォローアップ: TVer URL切替、総合のみの操作、その他／年齢制限 (2026-12-17)

- TVer を URL で切り替えるようにした (src/refresh.rs、channels.toml)。
  各系列には安定した URL がある (タブクリック後の遷移先を 2 回確認:
  日テレ系 /live/ntv、テレ朝系 /live/ex、TBS系 /live/tbs、
  テレ東系 /live/tx、フジ系 /live/cx。番組ごとに変わる URL ではない)。
  エントリは直接その URL を開くため、一覧ページを開いてタブを
  クリックするより速い。未知の系列 (将来の独立局) は従来通り一覧
  ページ + click_css にフォールバックする。
- 停止ボタン・停止中ステータス・音声切り替えを「総合」ジャンルのみ
  にした (src/app.rs)。1seg (地デジ) チャンネルは総合にしかない
  ため、これらの操作も総合のみに表示する。他のジャンルでは Web
  チャンネルのみ表示される。将来の BS/CS 対応では元に戻すかもしれ
  ない (ソースに注釈あり)。
- ABEMA の CM チャンネルを新設の「その他」ジャンルに移した
  (src/config.rs、src/refresh.rs、channels.toml)。API
  (https://api.abema.io/v1/channels) には CM チャンネルは
  「commercial | CMチャンネル」1ch のみ。「CM」を含む名前は
  「その他」になる (特定のジャンルが決まる名前はそちらが優先)。
  CM チャンネル (CM 専用のチャンネル) が対象で、コマーシャル一般の
  ことではない。
- Rチャンネル TV の年齢制限チャンネル (5ch) を新設の「年齢制限」
  ジャンルに入れた (src/config.rs、src/refresh.rs、channels.toml)。
  名前と ID は TV ページが読み込むバックエンド API から取得する
  (genreId 14、R15+; セクシーエンタメチャンネル、おとなの歓楽街 by
  MEN'S NECO、アイドル・グラビア、刺激ストロング、映画（年齢制限あり）)。
  エントリは `?channel=<id>` の URL。一覧に表示するのみで、年齢制限の
  内容自体は tv-viewer では再生しない。ジャンルは将来の CS 対応でも
  使う。`ChromeBackend::click_css` (多段階の WebDriver 操作用の
  ヘルパー) を src/chrome.rs に追加した (年齢制限チャンネルの調査で
  追加したが、名前は API から取得する方針に変わったため汎用ヘルパー
  として残す)。
- 一時的な診断テスト diag_tver_urls_and_rchannel_age を削除した
  (調査用。TVer URL と Rチャンネル年齢制限の名前は上記の通り確定)。

## チャンネル更新のフォローアップ (2026-12-17)

- 「チャンネル更新」ボタンの Chrome をヘッドレス化した
  (src/chrome.rs、src/refresh.rs)。更新はデータ取得だけなので、
  ブラウザウィンドウがデスクトップに表示されなくなった。
  `ChromeBackend::start_headless_with_profile` を新設し、
  `--headless=new` で起動する (再生用の Chrome は従来通り表示)。
- TVer をチャンネルごとのエントリにした (src/refresh.rs、
  channels.toml、src/chrome.rs)。`.ChannelTabs_officialIcon__* >
  span` の aria-label (日テレ系、テレ朝系、TBS系、テレ東系、
  フジ系) から取得し、各エントリはライブ一覧ページを開いて
  ネットワークタブをクリックする (click_css)。タブのクリックで
  実際にチャンネルが切り替わることを確認した (日テレ→テレビ朝日、
  aria-selected も切り替わる)。件数は決め打ちしない (独立局が
  増える可能性があるため)。DRM テストの代表 TVer チャンネルは
  tver-fuji に変更した。
- TBS FREE をチャンネル取得に対応させた (src/refresh.rs、
  channels.toml)。`.sliderRefocus` の要素を全て取得し、
  aria-label (チャンネル名) とリンクからエントリを作る (現在は
  24時間ニュースのみ)。単一チャンネルの決め打ちはしない。
  `<a>` は `.sliderRefocus` の子ではなく兄弟要素
  (.title-card-title 内) にあるため、`closest('.title-card')`
  経由で取得する (これが原因で最初は 0 件になっていた)。
- `fetch_names` をポーリング化した (src/refresh.rs)。React
  ページは描画が遅れるため、単発の eval では要素がまだ無く
  0 件になることがある。30 秒まで 2 秒おきに再試行する
  (Rチャンネルと同じ方式)。
- TVer / TBS FREE のセクション見出しコメントを、生成する
  エントリ文字列に含めるようにした (src/refresh.rs)。更新は
  BEGIN/END マーカー間の内容を全て置き換えるため、見出し
  コメントを channels.toml 側だけに書くと最初の更新で消えて
  しまう (GUI テストで確認)。
- 地デジのチャンネル一覧は「総合」ジャンルでのみ表示する
  (src/app.rs)。「地デジ:」ラベルとチャンネルボタンは
  genre_filter が「総合」のときだけ描画し、停止／状態／音声の
  操作は全ジャンルで表示したままにした。1seg チャンネルは
  全て「総合」なので、ジャンルフィルタだけでも表示されないが、
  ラベルまで明示的に隠すようにした。
- 1seg の受信状態をチャンネル名の手前に記号で表示する
  (src/app.rs)。再生中のチャンネルのボタンに、ロック時は緑の
  「●」、同期中は黄色の「○」を付ける (RichText)。従来の
  別表示「● ロック」「○ 同期中…」は廃止し、停止中のみ
  「○ 停止中」を表示する。
- Rチャンネル TV の調査 (エントリ化は保留、src/refresh.rs
  には変更なし)。ジャンル切替は `<select name="ジャンル">`
  (13 選択肢: 全57チャンネル + 12 ジャンル、年齢制限は
  value=14) で、タブボタンは存在しない。既定表示は 52ch
  (chlogo の alt)。JS での切替 (value 代入、ネイティブ
  setter + change イベント、option.click()) では一覧が
  再フィルタされず、年齢制限の 5ch の名前は未確認。
  確実な方法は WebDriver のクリック (TVer の click_css と
  同じ方式) と考えられるが、未実施。年齢制限チャンネルの
  扱い (表示するか除外するか) も含め、判断は保留。
- README の「サイト運営者の皆様へのお願い」に Chrome にも
  言及した。tv-viewer は Chromium (CEF) だけでなく実 Chrome
  (Selenium 経由) でも UA 偽装をするため、タイトルと本文に
  Chrome を追加した (趣旨は変更なし)。

## genre-channels を main にマージ + ジャンル判定の拡充 (2026-12-17)

- genre-channels ブランチ (2d5e880、5ac94b7) を main (e3107cf) に
  マージした (マージコミット 3120d38)。競合は CHANGELOG.md のみ
  (両方とも先頭に項目を追加)。src/chrome.rs は自動マージ
  (DRM テスト軽量化と click_css の両方が残る)。ビルド OK、テスト
  29 passed / 4 ignored、録画 ch27 TS のヘッドレス復号 424 フレーム、
  DRM 軽量化テスト PASS (76.73s、EME ok 5ch、再生 3ch)。
- 「すべて」をジャンル選択から削除した (src/app.rs、src/config.rs)。
  ラジオボタンはチャンネルがあるジャンルのみ (総合 / ニュース /
  スポーツ / ドラマ / アニメ / ゲーム / VTuber)。既定は「総合」
  (1seg 9ch が総合で、最初のジャンル)。「すべて」を表す特別な値は
  除去した。
- 地上波 (1seg) のセクション見出しを「チャンネル:」から「地デジ:」
  に変更した (src/app.rs)。「チャンネル更新」ボタンや Web チャンネル
  のラベルは対象外。
- ABEMA のジャンル判定を拡充した (src/refresh.rs: `genre_name`、
  旧 `abema_genre_name` を汎用化)。追加ルール (優先順位は既存の
  ドラマ／アニメ／ニュースの後): 「コメディ」「ロマンス」→ ドラマ、
  「麻雀」「将棋」→ ゲーム、「SPORTS」「格闘」「プロレス」「競輪」
  「オートレース」「釣り」→ スポーツ、「HIPHOP」→ 音楽、「異世界」
  「ファンタジー」「ジャンプ」→ アニメ (「ジャンプ」は広すぎる
  可能性があるため、ソースに注釈あり。後で見直すかもしれない)。
  「NEWS」に加え、かなの「ニュース」もニュースにする
  (24時間ニュース用)。
- ジャンルが名前から確定できない ABEMA チャンネルは、Wikipedia
  (日本語版) でアニメ判定する (src/refresh.rs、ureq)。チャンネル名
  (「チャンネル」除去) を記事タイトルとして MediaWiki API
  (ja.wikipedia.org/w/api.php) で取得し、「Infobox animanga」または
  「TVAnime」があればアニメにする。「[名前]」と「[名前] (アニメ)」
  の両方を検査する (曖昧さ回避)。チャンネル更新ボタンを押したとき
  のみ実行し、結果は channels.toml に書き込む (起動時は問い合わせ
  ない)。適切な User-Agent を付ける。ページがない場合や取得に失敗
  した場合は総合のまま。確認済み: ちびまる子ちゃんは Infobox
  animanga あり、麻雀はなし、異世界・ファンタジーは記事なし。
  ABEMA API (api.abema.io/v1/channels) にはジャンル／カテゴリ情報は
  ない (キー: broadcastRegionPolicy、gnid、id、name、playback、
  status のみ)。そのため名前ベースの判定が唯一の方法。
- TBS FREE: セレクタの綴り誤りを修正 (`.liderRefocus` →
  `.sliderRefocus`、src/refresh.rs)。aria-label「24時間ニュース」、
  リンク /live_event/simul-02。ライブはこの 1ch のみ。ジャンル判定
  を ABEMA 専用にせず汎用化し (genre_name)、TBS FREE のエントリに
  `genre = "ニュース"` を付けた (channels.toml)。ジャンルが確定
  できない TBS FREE チャンネルにも Wikipedia 判定を適用する。
- TVer: チャンネル名は `.ChannelTabs_officialIcon__* > span` の
  aria-label (日テレ系、テレ朝系、TBS系、テレ東系、フジ系)。件数を
  5 に決め打ちしない (独立局が増える可能性があるため)。取得できた
  チャンネルをそのまま使う。地上波系列なのでジャンルは総合
  (genre_name は None を返す)。
- チャンネル一覧の並び順を、ジャンル内で国内 → 海外 → 韓国 →
  中国にした (src/app.rs: `region_order`)。キーワードは実際の
  ABEMA チャンネル名から決めた (「海外ドラマ映画」が海外、
  「韓国…」が韓国、「中国…」が中国、それ以外は国内)。「K」を接頭辞
  に持つ名前 (「K WORLD」「K-POP」など、「K 」または「K-」で始まる
  もの) も韓国にする (K-POP、Kドラマ)。「K」が単語の途中にある
  だけのものは韓国にしない。
- GUI テスト (Xvfb): ラジオボタンに「すべて」なし、既定「総合」、
  「地デジ」表示、ニュース 4ch (ABEMA NEWS、ABEMA NEWS会見、
  YouTube Live ニュース、TBS FREE)、アニメ 26ch、スポーツ 1ch
  (YouTube Live スポーツ)、ドラマ 9ch が国内→海外→韓国→中国の順
  (映画、映画2、国内、海外映画1、韓国、韓国2、韓国なつかし、
  韓国時代劇、中国)、1seg ch27 ライブ 15.0fps を確認。ABEMA の
  新ルール (麻雀、SPORTS、釣り、ジャンプなど) は、channels.toml
  を次に「チャンネル更新」したときに反映される (現行の
  channels.toml は旧ルールで生成されたため)。

## ABEMA NEWS をニュースジャンルに + ジャンル選択をラジオボタンに (2026-12-17)

- ABEMA の「NEWS」を含むチャンネル (ABEMA NEWS、ABEMA NEWS会見) を
  「ニュース」ジャンルに入れた (src/refresh.rs: `abema_genre_name`)。
  名前はそのままにする。「NEWS」を除くと「ABEMA NEWS」が「ABEMA」に
  なり、既存の「ABEMA」(abema-anime、アニメ) と重なるため。「ABEMA
  NEWS」はチャンネル名そのものなので残す。ニュースジャンルは 3ch
  (ABEMA NEWS、ABEMA NEWS会見、YouTube Live ニュース)。
- ジャンル選択の UI をドロップダウン (ComboBox) からラジオボタンに
  変更した (src/app.rs)。ドロップダウンを開くと、別ウィンドウで親の
  上に表示される Chrome に隠れて消えてしまうため。ラジオボタンは親
  ウィンドウ内に常時表示されるので隠れない。チャンネルがあるジャン
  ルのみ表示し、「すべて」も選択肢に入れる。横並びで折り返す。
- チャンネル更新ボタンのテスト: GUI で「チャンネル更新」を押し、
  「更新中…」→ 完了サマリ「チャンネル更新: ABEMA 58ch / Rチャンネル
  104ch / TVer 5ch (日テレ系、テレ朝系、TBS系、テレ東系、フジ系)」
  を確認。`channels.toml` は生成内容が既存と同一だったため書き換え
  られなかった (更新は内容が変わった場合のみ書き込む)。これは
  ABEMA の NEWS ジャンル付けが更新ボタン経由でも同じ結果になる
  ことの確認になっている。
- 検証: build OK、cargo test 26 passed、ヘッドレス復号 424 フレーム、
  GUI テストでラジオボタンの表示・ニュース 3ch / アニメ 26ch への
  フィルタ・1seg ch27 の表示を確認。

## ジャンル別のチャンネル表示 + チャンネル更新ボタン (2026-12-17)

- ジャンル別のチャンネル表示: 画面上部に「ジャンル:」ドロップダウンを
  追加し、選んだジャンルだけをチャンネルリストに表示する。「すべて」
  (既定) では全チャンネル。ジャンルは `channels.toml` の `genre`
  フィールドで指定し、ないものは「総合」(1seg 全チャンネルなど)。
  (src/config.rs: `genre` / `GENRES`, src/app.rs: フィルタ + ドロップダウン)
- ジャンル一覧は Rチャンネル TV のジャンルタブをベースにしている
  (2026-12-17 確認: ニュース／報道, スポーツ, 情報／ワイドショー,
  ドラマ, 音楽, バラエティ, 映画, アニメ／特撮, ドキュメンタリー／教養,
  趣味／教育, キッズ, その他（年齢制限）; 「全57チャンネル」)。
  短い名前でサービスをまたいで共有 (ニュース / アニメ)。
  ゲーム / VTuber を追加。「その他（年齢制限）」は含めない。
- 割り当て: ゲーム = Twitch / ニコ生「ゲーム」/「ニコ生ゲーム」/
  YouTube Live ゲーム; VTuber = ニコ生「VTuber」;
  ニュース = YouTube Live ニュース; スポーツ = YouTube Live スポーツ;
  ドラマ = ABEMA「ドラマ」「時代劇」含む (名前から「ドラマ」を除く、
  「時代劇」は残す); アニメ = ABEMA「アニメ」含む (名前から「アニメ」
  を除く)。ABEMA 59ch → ドラマ 9ch / アニメ 26ch / その他 24ch。
  新規エントリ: ニコ生ゲーム / ニコ生ゲーム / ニコ生 VTuber /
  YouTube Live ゲーム / ニュース / スポーツ (計 73 Web エントリ)。
- チャンネル更新ボタン (src/refresh.rs): 押すと使い捨て Chrome
  プロファイルで各サイトを開き、チャンネル名と ID を取得して
  `channels.toml` の自動更新セクション (ABEMA / RCHANNEL-TV
  マーカー間) を書き換えて再読み込みする。ABEMA は API から取得
  (ドラマ／アニメのジャンル + 名前短縮も適用)。TVer / TBS FREE /
  NHK は名前の抽出のみ。更新中はステータスに「更新中…」を表示し、
  結果をステータス行に出す。
- Rチャンネル TV の自動操作切り替え (src/chrome.rs): WebChannel に
  `click_css` を書くと、ページを開いたあとその CSS セレクタの要素を
  Selenium (WebDriver クリック) でクリックして切り替える。
  Rチャンネル TV の各チャンネルは URL がないため、この仕組みで対応
  する予定。ただし `div.chakra-skeleton > img` の alt 属性は
  チャンネル名ではなく現在放送中の番組タイトルであることが判明
  (2026-12-17) したため、alt からチャンネルごとのエントリは作らず、
  単一の Rチャンネル TV エントリのまま。安定したチャンネル名の
  セレクタが確認でき次第、チャンネルごとのエントリを作る。
- TVer のライブチャンネル名は `.ChannelTabs_officialIcon__* > span`
  の aria-label から取得できることを確認 (日テレ系 / テレ朝系 /
  TBS系 / テレ東系 / フジ系)。TBS FREE の `.liderRefocus` は
  0 件で、セレクタを確認できなかった (要再調査)。
  NHK は https://www.web.nhk/tv/e1 の「放送中」→
  「同時配信中の他の番組」を確認。
- YouTube Live の /feed/live はログアウト状態では空のため、
  「Live Now」カテゴリはトピックハブ (youtube.com/gaming /
  /news / /sports) をエントリにした。
- 検証: cargo build --release OK (7m58s)、cargo test --release
  26 passed / 0 failed / 4 ignored (新規 2 件含む:
  abema_genre_name_rules, replace_section_markers)。
  録画 ch27 TS ヘッドレス復号 424 フレーム (audio 663)。
  Xvfb GUI テスト: ジャンルドロップダウンが表示され「アニメ」で
  26ch にフィルタされること、チャンネル更新ボタンがクラッシュせず
  ABEMA 58ch / Rチャンネル 104ch / TVer 5ch を取得して
  channels.toml を書き換えること、1seg ch27 のライブ表示
  (320x180 15.0fps) を確認。更新ボタンの初回実行で ABEMA 名に
  「チャンネル」が残る不具合を発見し修正済み
  (abema_genre_name が「チャンネル」も除去するようにした)。

## make install で WidevineCdm を複製しない (2026-12-17)

### 変更
- `make install` (install-cef) で `WidevineCdm/` を `$(BINDIR)/` へ
  `cp -rf` で複製するのをやめ、`/opt/google/chrome/WidevineCdm` への
  シンボリックリンクを置くようにした。Chrome 側の CDM が無い場合は
  `target/release/WidevineCdm` (bundle_cef.sh が置いた staging コピー)
  へのリンクにフォールバックする。Chrome 側へのリンクは `cargo clean`
  で build tree が消えても切れない。
- 既にインストール済みの実ディレクトリがある場合はリンクに置き換える。
  `make uninstall` はリンクだけを消す (リンク先は触らない)。
- DRM テスト (`chrome_drm_services`) を軽量化した。既定では代表チャンネル
  (TVer VOD、ABEMA NEWS、Twitch、NHK ONE G/E) のみで、数分から1分程度に
  短縮。フル67チャンネルの EME 確認はリリース時のみで、`TV_VIEWER_FULL_DRM_TEST=1`
  でオプトインする。

### 検証
- パッチ作成時にローカルで `make install-cef` を疑似環境で実行し、
  新規インストール・既存コピーからの置き換え・`make uninstall` での
  リンク除去を確認済み。
- `make install` を実機で実行し、インストール済みの
  `WidevineCdm` が `/opt/google/chrome/WidevineCdm` へのシンボリック
  リンクであること (実コピーではないこと)、以前インストールされていた
  コピー済みディレクトリがリンクに置き換わったことを `ls -l` で確認。
  Chrome 側の `/opt/google/chrome/WidevineCdm` は触っていない
  (manifest.json の mtime は 2026-12-02 のまま)。
- `cargo build --release` OK、`cargo test --release` 24 passed / 0 failed /
  4 ignored。録画 ch27 TS のヘッドレス復号 424 フレーム (1seg 回帰 OK)。
- DRM テスト (軽量化版、代表 5 チャンネル): PASS、67.77 秒 (フル版は
  480.50 秒)。TVer VOD・ABEMA NEWS・Twitch で EME 解決＋再生確認、
  NHK ONE (G/E) は EME 解決するが動画なし (ログイン壁、想定通り)。
  自動化インフォバーが表示されないことも GUI で確認 (ABEMA NEWS の
  スクリーンショット)。

## 全 Web チャンネルを selenium-chrome に切り替え + ライブページ優先・チャンネルごとの表示 (2026-12-15)

### 変更
- 全67エントリの `backend` を `selenium-chrome` にした (YouTube Live、
  Rチャンネル、TBS FREE、ニコニコ生放送を CEF から切り替え。TVer /
  ABEMA / NHK ONE / Twitch は既に selenium-chrome)。8サービス +
  ABEMA 59チャンネル。
- CEF と Servo はフォールバックとして残す。コードは削除しない
  (`src/web.rs`、`src/servo.rs`、`scripts/fetch_servoshell.sh`)。
  `backend` オプション (cef / selenium-chrome / servo) は引き続き選べる。
  既定のバックエンドは `cef` のまま。
- ライブページ優先・チャンネルごとの表示: 1seg と同じようにチャンネル
  単位のエントリを並べた。
  - TVer ライブ (`https://tver.jp/live/`): リアルタイム配信のライブ
    一覧ページ。各局のタブがある。TVer のライブ URL は番組ごと
    (`tver.jp/live/simul/<id>`、ローテーションする) のため、局ごとの
    固定 URL は作れない。トップページ (`tver.jp/`) からライブ一覧に
    変更した。
  - ABEMA: チャンネル単位のエントリを 59ch 追加した
    (`https://abema.tv/now-on-air/<id>`)。チャンネル名と ID は
    `https://abema.tv/timetable` の「チャンネル別」から取得した
    (API `https://api.abema.io/v1/channels` と同じ一覧)。裸の
    `https://abema.tv/now-on-air` は存在しない (2026-12-15 に 404 を確認)
    が、`/now-on-air/<id>` は存在する (59 URL 全て HTTP 200 を確認)。
    チャンネル編成は頻繁に変わるため、この一覧は 2026-12-15 の
    スナップショットで、将来の更新が必要になる可能性がある。トップページ
    (`https://abema.tv/`) のエントリは削除した。チャンネル名は短くして
    ある (「チャンネル」を除く。例: ABEMA NEWSチャンネル → ABEMA NEWS)。
    ABEMA のチャンネル一覧は `channels.toml` のコメントにも日付を書いた。
  - NHK ONE を NHK G (`https://www.web.nhk/tv/g1`) と NHK E
    (`https://www.web.nhk/tv/e1`) の2エントリに分けた。
    Eテレのページが存在することは 2026-12-15 に確認済み。
  - Rチャンネル (`https://channel.rakuten.co.jp/`): 55チャンネル
    (2026-12-01) あり、チャンネルは `?channel=<数字>` の ID で指定するが
    ID とチャンネルの対応が公開情報から確認できないため、トップページ
    (ライブ一覧) をエントリにする。
  - YouTube Live (`https://www.youtube.com/feed/live`)、Twitch
    (`https://www.twitch.tv/`)、ニコニコ生放送
    (`https://live.nicovideo.jp/`) はライブ一覧・フィードページを
    エントリにする (配信中の個別番組は動的なため固定のチャンネル一覧は
    作らない)。
  - TBS FREE (`https://cu.tbs.co.jp/playlist/simul`): 同時配信
    (ライブ) ページをエントリにした (利用者から教えてもらった URL) 。
    selenium-chrome に切り替えた。
- README のサービス表・バックエンド説明を更新した。`src/config.rs` /
  `src/app.rs` のコメントも更新した (ロジックの変更なし)。

### 既知の問題
- 実機デスクトップで、マウスカーソルが消えることがある (原因不明。
  2026-12-15 に利用者が報告。未調査)。

### 検証 (2026-12-15, Xvfb + xfwm4)
- `cargo build --release` OK、`cargo test --release` 24 passed / 0 failed /
  4 ignored、録画 ch27 TS のヘッドレス復号 424 フレーム (1seg 回帰 OK)。
- GUI テスト (全9サービスを `tv-viewer --web <id>` で起動、スクリーンショット
  `gui-<id>.jpg`): 全ページ表示可。
  - Rチャンネル: ライブ一覧ページ表示可 (日テレNEWS 12/15 17:00-18:00、
    視聴するボタン、チャンネル一覧)。大きな楽天広告モーダルが中央を覆う。
    読み込みが重く、ページの load イベントが 45 秒でタイムアウトする
    ことがある (ページ自体は表示される)。
  - TVer ライブ: ライブ一覧ページ表示可 (各局のタブ、リアルタイム、
    配信予定の番組)。
  - ABEMA (トップページ。当時は1エントリ): ページ表示可 (番組と視聴する
    ボタン、番組サムネイル)。59チャンネルへの置き換え後、ABEMA NEWS
    チャンネル (`now-on-air/abema-news`) の GUI 表示も確認済み (生 18時のLIVEニュース、
    12月15日(火) 18:00〜19:00)。スクリーンショット `gui2-abema-news.jpg`。
  - YouTube Live: `/feed/live` は空 (ライブ配信の一覧が表示されない。
    サーバ側の挙動)。ページ自体は表示される。
  - NHK ONE (NHK G / NHK E): 両方ともページ表示可 (G 総合 / Eテレ、
    現在放送中)。「NHK ONE アカウント登録のお願い」モーダルが出て、
    ログインなしでは動画なし (従来通り)。
  - TBS FREE: 同時配信ページ表示可 (TBS FREE ヘッダ、Live/Stream タブ、
    「LIVE 配信中」バッジ)。新 URL (`/playlist/simul`) で確認。
  - ニコニコ生放送: ページ表示可 (ヘッダ、検索、放送するボタン、
    トップナビ)。
  - Twitch: フロントページ表示可 (ライブバッジ付きの配信)。
- DRM テスト (`chrome_drm_services`, Xvfb): 1 passed / 0 failed、480.50 秒。67 チャンネル全てで EME (Widevine) 解決 ok。
  再生確認: TVer は VOD エピソード (`tver.jp/episodes/epli40zg68`、blob 1280x720、currentTime が進む) で再生、ABEMA NEWS は
  `now-on-air/abema-news` でアンケート回答後に再生、Twitch はフロントページで再生。
  NHK ONE (NHK G / NHK E) は EME 解決するが動画なし (ログイン壁、従来通り)。
  その他のチャンネルは EME 解決＋ランディングページ表示まで確認。
  注: TVer ライブ一覧ページの番組は配信予定の時間帯だと再生されないため、
  再生確認は常に視聴可能な VOD エピソードで行っている。
- 自動化インフォバー: `excludeSwitches: ["enable-automation"]` をセッション作成時に設定
  (`src/chrome.rs` の `create_session`) し、Chrome ウィンドウ上部の「Chrome は自動テスト
  ソフトウェアによって制御されています」インフォバーを消した。`--disable-infobars` は
  現在は効かないため使っていない。GUI 確認済み (スクリーンショット
  `gui2-abema-news.jpg` / `gui2-tver.jpg` でインフォバーなし)。

## Chrome ウィンドウ連動の不具合修正 (初期位置・ドラッグ時の隠れ) (2026-12-15)

### 不具合と原因
- 起動直後に Chrome ウィンドウが間違った初期位置に表示され、しばらく
  してから正しいタイル位置へ移動した。原因は2つ: (1) 初回の Navigate
  が Follow より先に送られ、セッション作成時の `--window-position`
  がデフォルト (100,100) になっていた。(2) ドライバスレッドがセッション
  作成＋ナビゲーション中はブロックされ、ウィンドウの発見・適用が
  ナビゲーション完了まで待たされていた (約2秒)。
- 親ウィンドウをドラッグすると Chrome ウィンドウが親の下に隠れることが
  あった。原因は raise が 500ms の tick 任せで、ドラッグ中の親は WM が
  繰り返し前面に出すため、Chrome が下に回り続けた。

### 修正
- `WM_TRANSIENT_FOR` を Chrome ウィンドウに設定して親を指すようにした
  (`src/xwin.rs`: `set_transient_for`)。WM が Chrome を親の上に保つ。
  `_NET_WM_STATE_ABOVE` (常に最前面) は使わない (他のアプリまで覆うため)。
- ウィンドウ発見時・Follow 受信時・矩形変化時に tick を待たず即座に
  適用するようにした。ドライバのループはセッションがある間、ウィンドウが
  見つかるまで毎反復発見を試みる (fast-poll)。発見したら tick が即座に
  適用する。
- GUI は Chrome への Navigate を1フレーム遅らせるようにした
  (`pending_chrome_navigate`)。Follow を先に送ってから Navigate する
  ことで、セッション作成時の `--window-position` がタイル矩形になる。
  タイル矩形が現れない場合の 2秒フォールバック付き。切替・終了時は
  pending を破棄する。
- ドライバは Navigate でセッション作成直後 (goto 前) にも発見・適用する
  ようにした。
- `frame_geometry` (フレームの root 相対形状) を追加。発見時のログに
  装飾除去前後のフレーム形状と要求した矩形を出すようにした。

### `--window-position` の検証 (xfwm4)
- `--window-position` はフラグとしては存在するが、WM が上書きできる。
  今回の測定では、画面に収まるタイル矩形 (5,102,960,542) を指定した
  場合、内容領域が要求通りの位置に置かれた (フレームは装飾込みで
  (0,73,970,576))。つまり画面に収まる限り xfwm4 でも効く。
  以前のデフォルト (100,100,1280,720) は画面からはみ出すため WM が
  (0,46) へ移動させており、`--window-position` が無視されたのではなく
  WM のフィット処理だった。したがって `--window-position` をあてにせず、
  X11 (ConfigureWindow) での即時適用が信頼できる経路のままである。

### 検証 (2026-12-15, Xvfb + xfwm4)
- `cargo build --release` / `cargo test --release` (24 passed) / 録画
  ch27 TS のヘッドレス復号 424 フレーム (回帰 OK)。
- 起動直後: TVer が起動3秒で既にタイル位置に表示され、間違った位置の
  表示は見られなかった。セッション作成の位置要求はタイル矩形
  (5,102,960,542)、発見・適用はナビゲーション完了より先に済んだ。
- ドラッグ: 親を (+200,+100) ドラッグし、Chrome が同じだけ追従して
  タイル上に表示され続けた。ドラッグ途中・直後とも隠れず、スタック順も
  Chrome が親の上のまま。
- 切替: TVer→ch27 (1seg 15.0fps、同期表示99、破棄0) →Twitch (ライブ
  再生中) と最小化・復帰が従来通り動いた。

## tv-viewer への復帰と Chrome ウィンドウの連動 (2026-12-15)

### 変更
- リポジトリ名・パッケージ名・バイナリ名を `tv-viewer` に戻した
  (2026-12-15 15:30 の `tv-viewer-native` へのリネームを取り消し)。
  `.desktop` は `tv-viewer.desktop` (Name・Exec・Icon も同名)、
  アイコンは `assets/tv-viewer.svg`。プロファイルパスも
  `~/.cache/tv-viewer/` に戻した。環境変数 (`TV_VIEWER_*`) は変更なし。
  ローカルクローンは `~/tv-viewer-native` から `~/tv-viewer` に移動。
  リモート URL を `git@github.com:zeroshiki-muse/tv-viewer.git` に更新。
- README の非推奨の注意書きを削除した。新しい Chrome ベースの
  アプリを作る案は取りやめ、Chrome 連携は tv-viewer の中で進める。
- Servo バックエンドの非採用は維持する (Twitch は
  `selenium-chrome` のまま。コードは `src/servo.rs` に残す)。

### Chrome ウィンドウの装飾除去と親ウィンドウへの連動
- selenium-chrome バックエンドの Chrome を `--app=<URL>` モード
  (タブ・アドレスバーなし) で起動し、`--window-size` /
  `--window-position` で初期位置・大きさを指定するようにした。
- X11 の `_MOTIF_WM_HINTS` でタイトルバー・枠を消す (xfwm4 で
  確認済み)。`xprop -f _MOTIF_WM_HINTS 32c` は型が CARDINAL になり
  xfwm4 に無視されるため、プロパティの型を `_MOTIF_WM_HINTS`
  アトムにして書き込む必要がある。実装は `src/xwin.rs` (std のみで
  X11 プロトコルを直接話す。xdotool / xprop への依存なし)。
- 親 (egui) ウィンドウの位置・大きさとビデオタイルのウィンドウ内
  位置から Chrome ウィンドウをタイル領域にぴったり重ね、親の
  移動・リサイズに追従させる (GUI がタイルの画面上の矩形を
  `ChromeCmd::Follow` でドライバスレッドに送り、ドライバスレッド
  が X11 の ConfigureWindow で移動・リサイズする。約 500 ms ごとの
  キープアライブで親の直上に上げ直すため、親をクリックして親が
  手前に来ても Chrome が戻る)。
- 親を最小化すると Chrome ウィンドウも隠れ、復帰すると再表示される
  (ドライバスレッドが 500 ms ごとに親の map 状態とワークスペースを
  X11 で確認)。チャンネル切替時 (1seg / CEF への切替時) には
  Chrome ウィンドウを閉じる (従来通り)。
- 制限: X11 限定。フォーカスは親と Chrome で別々。速いドラッグでは
  Chrome が一瞬遅れる。別ワークスペースでは Chrome は隠れる。

## tv-viewer-native へのリネームと非推奨化 (2026-12-15)

### 変更
- リポジトリを `zeroshiki-muse/tv-viewer` から
  `zeroshiki-muse/tv-viewer-native` にリネーム (GitHub 上でリネーム済み。
  旧 URL は新 URL へ 301 リダイレクト)。
- パッケージ名・バイナリ名を `tv-viewer-native` に変更 (Cargo.toml)。
  `.desktop` は `tv-viewer-native.desktop` (Name・Exec・Icon も同名)、
  アイコンは `assets/tv-viewer-native.svg`。Makefile の `BIN` も変更。
- ウィンドウタイトル、プロファイルパス
  (`~/.cache/tv-viewer-native/cef` /
  `~/.cache/tv-viewer-native/chrome`)、一時ファイル名も新名に統一。
  環境変数 (`TV_VIEWER_*`) は変更なし。
- ローカルクローンは `~/tv-viewer` から `~/tv-viewer-native` に移動。
  リモート URL を `git@github.com:zeroshiki-muse/tv-viewer-native.git`
  に更新。
- `make uninstall` で旧名のインストール物を外し、`make install` で
  新名で入れ直した (旧 `tv-viewer` バイナリ・`.desktop` は残さない)。

### 非推奨化
- このリポジトリは非推奨。後継は `tv-viewer` の名前を引き継ぐ新しい
  Chrome ベースのアプリ (作成予定)。本リポジトリはネイティブ実装
  (CEF 埋め込み + 1seg) の参考として残す。

## Servo バックエンドの非採用 (2026-12-15)

### 決定
- Servo バックエンド (servoshell) は実装済みだが採用しないことにした。
  理由: 別ウィンドウになること、音が出ないこと、速度が遅いこと。
- Twitch の `backend` を `servo` から `selenium-chrome` に戻した
  (実 Chrome で Twitch は再生できる)。
- コードは削除せず残す (`src/servo.rs`、`scripts/fetch_servoshell.sh`)。
  README と `channels.toml` の説明を「実装済みだが非採用」に更新した。


時系列で、新しいものが上に来る。現在の使い方は `README.md` を参照。

## Servo バックエンドの追加 (2026-12-15)

### 調査
- Servo 0.9.0 (nightly、プリビルド servoshell) を調査。`servo`
  クレートの埋め込みは、SpiderMonkey を含む Servo 全体を tv-viewer
  のビルドに含めることになり、このクラスのマシンでは現実的でない
  ため、プリビルド servoshell を子プロセスで起動する形にした
  (selenium-chrome と同じ形)。
- GStreamer 1.28.2 で avdec_h264 / openh264dec / avdec_aac を確認。
  servoshell の必要ライブラリ libgstwebrtc-1.0.so.0 もある。
- servoshell の UA は `Mozilla/5.0 (X11; Linux x86_64; rv:153.0)
  Servo/0.9.0 Firefox/153.0`。

### 変更
- `src/servo.rs` を追加。servoshell の探索順は
  `TV_VIEWER_SERVOSHELL` → `~/.local/bin/servoshell` →
  `~/.local/share/servo/servo/servoshell` → PATH。
  `scripts/fetch_servoshell.sh` で nightly を `~/.local/share/servo`
  に入れられる。
- `channels.toml` の `backend` に `servo` を追加。Twitch を
  `servo` に切り替えた。
- `src/app.rs` / `src/main.rs` / `src/config.rs` を変更。Servo も
  別ウィンドウバックエンドとして扱い (プレースホルダタイル、
  ステータス行の表示、終了時の後始末)、Chrome との相互切替で
  もう一方を閉じる。

### 検証 (2026-12-15)
- WebDriver 経由で servoshell を直接テスト: 直接の H.264 MP4 は
  再生可 (readyState 4、currentTime が進む)。Twitch のフロント
  ページとチャンネルページが再生可 (ネイティブ HLS の .m3u8、
  currentTime が進む。スクリーンショットで映像を確認)。CEF の
  #4000 は出ない。
- `typeof MediaSource` と `navigator.requestMediaKeySystemAccess`
  は undefined (`--enable-experimental-web-platform-features` 付き
  でも同じ)。YouTube Live は再生不可 (MSE/DASH)。DRM サービスは
  Servo では不可のため selenium-chrome のまま。
- GUI テスト (Xvfb 下、`tv-viewer --web twitch`): servoshell ウィンドウ
  で Twitch の映像が動いていることを目視で確認 (4 秒間隔の 2 枚の
  スクリーンショットで、映像領域の 76.7% の画素が変化)。
  TVer (Chrome) → Twitch (Servo 再起動) → ch27 (1seg) の切替で、
  他方のバックエンドが閉じることを確認 (pgrep)。終了時に残存
  プロセス (tv-viewer / servoshell / chrome / chromedriver / rx1seg)
  が無いことを確認。

### 既知の制限
- チャンネル切替では servoshell を再起動する (URL 変更の IPC が
  無いため)。WebDriver 経由で使い回す形は将来作業。
- servoshell の終了は SIGKILL (きれいな終了の IPC が無いため)。
  ログイン状態が残らない可能性がある。
- `user_agent` はリテラル文字列と `iphone-safari` のみ有効。
  エンジン由来のプリセット (`windows-chrome` / `android-chrome`)
  は servoshell 自身の UA が分からないため無視される。

## .desktop ファイルと make install の追加 (2026-12-15)

### 変更
- isdbt-viewer のものを流用し、Name・Exec・Icon を tv-viewer 用に変えた
  (`tv-viewer.desktop`、`assets/tv-viewer.svg`、オレンジのテレビ + 地球儀)。
- `Makefile` を追加。`make install` はバイナリ・.desktop・アイコンに加え、
  CEF のランタイムファイル (libcef.so 等、`locales/`、`WidevineCdm/`) も
  バイナリの隣にインストールする (`scripts/bundle_cef.sh` の流儀。
  バイナリは `-rpath $ORIGIN` でリンクされている)。
  `scripts/bundle_cef.sh` に実行権限を付けた (これまで `bash` 経由で呼んでいた)。
- `channels.toml` は tv-viewer の superset ([[web]] 8件)。インストール時に、
  既存のファイルに `[[web]]` が無ければ `.bak` に退避して superset に置き換え、
  あればそのまま残す。`make uninstall` は channels.toml / .bak を残す。
- README のインストール手順を `make install` 中心に書き直した。

### 検証 (2026-12-15)
- `desktop-file-validate` をパス。
- Xvfb 下で `gtk-launch tv-viewer` → 起動し、ch27 NHK G をライブ受信
  (ロック、320x180 15fps)。CEF のサブプロセス (zygote、NetworkService) も
  起動していることを確認。スクリーンショットで映像を確認。
- 録画 ch27 TS のヘッドレス復号: 424 フレーム (従来通り)。
- `make uninstall` / 再インストールを確認 (libcef.so、WidevineCdm を含む)。
- 注意: CEF の探索順の関係で `~/.local/share/cef` が存在する場合はそちらが
  優先され、`~/.local/bin` 隣の bundle は使われない (フォールバック用)。

## Chrome バイナリの場所を /opt/google/chrome/chrome に決め打ち (2026-12-15)

### 変更
- `chrome_binary()` の探索順 (環境変数 → PATH → /opt/...) をやめ、
  `/opt/google/chrome/chrome` を固定で使う形にした
  (`TV_VIEWER_CHROME` による上書きだけ残した)。PATH 探索はしない。
  `/usr/bin/google-chrome` は /etc/alternatives 経由のシンボリックリンク
  で、PATH 上のスタブにすり替わる恐れがあるため。
- 場所の根拠: `dpkg -L google-chrome-stable` で確認。パッケージの実ファイル
  (chrome 311MBバイナリ、google-chrome ランチャ、WidevineCdm/、
  chrome-sandbox) はすべて `/opt/google/chrome/` 配下にある。
  selenium-chrome バックエンドは google-chrome-stable パッケージの実 Chrome
  を使う。
- `resolve_chrome_binary()` を環境変数のみの純粋関数にし、決め打ちの
  テスト (`chrome_binary_is_hardcoded`、`chrome_binary_hardcoded_live`)
  を追加。統合テスト `chrome_drm_services` で TVer / ABEMA の再生を再確認。
- リポジトリ内のマシン固有の記述を整理: ホスト名への言及と個人名
  を汎用的な表現に置き換えた。

## DRM サービスを実 Chrome (Selenium) で再生 (2026-12-15)

### 変更
- `channels.toml` の `[[web]]` に `backend` を追加 (既定 `"cef"`。TVer /
  ABEMA / NHK ONE は `"selenium-chrome"`)。
- 新規 `src/chrome.rs`: thirtyfour 0.38.3 経由で chromedriver を子プロセス
  で起動し、実 Google Chrome を駆動する。Chrome は別ウィンドウで開く
  (egui タイル内には埋め込まない。タイルには「Chromeの別ウィンドウで
  再生中」と表示される)。チャンネル切替で URL を遷移させ、DRM チャンネル
  から離れるとき・アプリ終了時に Chrome を閉じる (DRM チャンネル同士の
  切替では使い回す)。`user_agent` は ChromeOptions の `--user-agent` で
  適用する (CEF のヘッダ上書きと違い、`navigator.userAgent` (JS 側) も
  変わる)。音声は Chrome のウィンドウからシステムの音声出力
  (PulseAudio 等) 経由で出る (1seg の cpal 経路は使わない)。
- chromedriver の探索順: `TV_VIEWER_CHROMEDRIVER` →
  `~/.local/bin/chromedriver` → PATH。Ubuntu 26.04 の
  `/usr/bin/chromedriver` は Chromium snap を呼ぶシェルスクリプトで、
  snap のサンドボックス内からは実 Chrome が見えずセッションを作れない
  (`no chrome binary at /usr/bin/google-chrome`) ため、PATH 上にあっても
  使わない。公式の Chrome for Testing の chromedriver (Chrome と同じ
  メジャーバージョン。実績: Chrome 159.0.8154.58 に対し 159.0.8154.59)
  を `~/.local/bin/chromedriver` に置く。
- `EvalAsync` (execute_async) を追加。EME のような Promise ベースの確認
  に使う (同期 execute では Promise が null になる)。
- selenium-chrome バックエンドは x86_64 Linux でのみ動作する (Google
  Chrome の Linux 版は公式には x86_64 のみで、32bit 版は廃止済み、ARM64
  の公式ビルドはない。ARM では Chromium はあるが実 Chrome はない)。
  ARM 機等では CEF バックエンドがフォールバックになる。
- 統合テスト `chrome_drm_services` (ignore 付き。
  `xvfb-run -a cargo test --release -- --ignored chrome_drm` で実行)。
  既定では代表チャンネル (TVer VOD、ABEMA NEWS、Twitch、NHK ONE G/E)
  のみ。フル67チャンネルは `TV_VIEWER_FULL_DRM_TEST=1` でオプトイン
  (リリース時のみ)。
  サイトごとの再生手順を内包: TVer は最初のエピソードリンクへ遷移、
  ABEMA はエピソードページで無料視聴アンケート (年齢・性別) に回答、
  NHK ONE は EME のみ確認。再生判定は最長 duration の動画が
  paused=false で currentTime が進むこと。自動再生ポリシー (音声付き
  play() はユーザー操作なしでは NotAllowedError) のため、テストでは
  ミュートして play() し、再生確認後にミュート解除する (実利用では
  Chrome ウィンドウでのクリックがユーザー操作になる)。
- 実装中の修正 (後学のため): thirtyfour 0.38 の `execute()` は
  `ScriptRet` を返す (`json()` で `Value` を取る)。同期 execute は
  スクリプトを関数本体として実行するため、値を返すには明示的な
  `return` が必要 (IIFE だけでは null になる)。

### 検証
- EME (`requestMediaKeySystemAccess('com.widevine.alpha')`) は 3 サービス
  すべてで解決。
- TVer: エピソード「南田南弁護士は天才肌 #9」(epli40zg68) の本編が再生
  される。15 秒のプリロール広告の後、blob (MSE) の本編 1280x720、
  duration 2702.8 秒、currentTime 2.16→5.17→8.18 と進む。
- ABEMA: エピソード「MISS KING #1」(90-2038_s1_p11)。無料視聴アンケート
  (年齢 30・男性で回答) の後、本編 blob 1920x1080、duration 2607.9 秒、
  currentTime 3.15→6.17→9.18 と進む。トップページのライブ配信も再生
  される (blob、paused=false)。
- NHK ONE: EME は解決するが、ログインなしでは `<video>` なし。
  「ご利用にあたって」の確認 + ログインが必要。ログインは利用者の作業。
- Xvfb GUI スモークテスト: TVer で Chrome 別ウィンドウが開く (タイトル
  「TVer - 無料で動画見放題 - Google Chrome」)。TVer→ABEMA は Chrome
  を使い回す。ABEMA→YouTube Live (CEF) で Chrome + chromedriver が終了
  し、CEF タイルに YouTube が表示される。YouTube Live→TVer で Chrome
  が再び開く。TVer→ch27 (1seg) で Chrome が終了し、ライブ 1seg が
  15.0fps・ロック表示で表示される。
- 回帰: 録画 ch27 TS のヘッドレス復号は 424 フレーム (従来通り)。
  ライブ ch27 は 15 秒で 1,315 パケット・484 フレーム・locked・
  dropped=0。単体テスト 12 passed。DRM 統合テスト 1 passed (69 秒)。

## モバイル User-Agent プリセットとサイト運営者へのお願い (2026-12-15)

### 変更
- `user_agent` プリセットに `android-chrome` と `iphone-safari` を追加
  (既定ではどのサイトにも適用しない。選択肢として用意するだけ)。
  - `android-chrome`: エンジン自身の UA から導出。プラットフォーム部分
    を `(Linux; Android 10; K)` (Chrome 110 以来の削減済み・固定値。
    実機の Android バージョンや機種名は入らない) に置き換え、`Mobile`
    を付ける。Chrome のバージョンはエンジンの実測値 (158.0.0.0) のまま。
    送られる文字列: `Mozilla/5.0 (Linux; Android 10; K)
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Mobile
    Safari/537.36`。
  - `iphone-safari`: エンジンの UA からは導出できない (別エンジン・別
    バージョン体系) ため、Safari 26 on iPhone の実際の文字列を定数として
    記録: `Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X)
    AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148
    Safari/604.1` (Safari 26 以来 `iPhone OS` トークンは iOS 18.x 値で
    固定され、Safari のバージョンは `Version/26.0` に入る)。Safari の進版
    で古くなる可能性があり、その場合は定数の更新かリテラル指定で対応する。
  - ユニットテスト 2 件追加 (`android-chrome` の導出、`iphone-safari`
    の文字列)。
- README に「サイト運営者の皆様へのお願い」節を追加。Chromium on Linux
  からの正規の視聴への対応を懇願する文面と、著作権法第20条第2項第3号
  への言及 (条文を正確に引用、出典明記。e-Gov 法令検索で確認)。
  プロジェクトの立場・理解として書き、「法的助言ではない」旨の留保を
  入れた。モバイル UA の注意点 (モバイル版レイアウトが返る、
  `navigator.userAgent` は Linux のまま、DRM・H.264 不足は解決しない)
  も併記した。

### 検証
- httpbin.org/user-agent で 3 プリセットすべての UA が実際に送られること
  を確認 (スクリーンショットで目視)。モバイルプリセットは「直す」ための
  ものではなく選択肢であり、前回の再確認結果 (UA 偽装で直ったサイトは
  なし。原因は DRM / H.264 不足) は変わらない。
- 回帰: 録画 ch27 TS のヘッドレス復号は 424 フレーム・音声 663 フレーム
  (従来通り)。ライブ ch27 はヘッドレス 15 秒で 3,671 パケット・同期率
  100%・ロックあり。Xvfb GUI でも 15.0fps・ロック表示・映像あり (NHK G)。
  `cargo test --release` 10 件パス。

## サイトごとの User-Agent 偽装 (2026-12-15)

### 経緯
- Linux/Chrome の UA を弾くサイトがあるのでは、という指摘から、サイト
  ごとの UA 偽装システムを入れて、繋がらなかった 5 サイト (NHK ONE /
  Twitch / TVer / ABEMA / Rチャンネル) を再確認した。ドングルの購入は
  この日キャンセルになったため、マルチビュー用のドングル増設は進めていない。

### 変更
- `channels.toml` の `[[web]]` に任意の `user_agent` を追加。`windows-chrome`
  (プリセット) かフル文字列のリテラルを指定できる。無指定 (既定) は偽装なし。
- `src/web.rs` に `resolve_user_agent` (プリセットはエンジン自身の UA の
  プラットフォーム部分だけを `(Windows NT 10.0; Win64; x64)` に置き換える。
  UA 文字列はでっち上げない。リテラルは `Mozilla/5.0 ...` のフル文字列のみ
  受け付け、CR/LF を含むものは拒否) と、リクエスト単位のヘッダ上書き
  (`CefRequestHandler` → `CefResourceRequestHandler::on_before_resource_load`
  で `User-Agent` ヘッダを `set_header_by_name`。`ReturnValue::CONTINUE` を
  返すこと。既定値は RV_CANCEL なので注意) を追加。グローバルの
  `CefSettings.user_agent` は使っていない (全サイトに適用されてしまうため)。
  ブラウザはチャンネル間で使い回すため、切替時に `WebBrowser::set_user_agent`
  で仕様を差し替えてから `load_url` する。
- `channels.toml` は最終的に NHK ONE だけ `user_agent = "windows-chrome"`
  を残した (下記の再確認結果による)。

### 検証
- UA が実際に送られていることを httpbin.org/user-agent で確認。
  偽装なし: `Mozilla/5.0 (X11; Linux x86_64) ... Chrome/158.0.0.0 ...`、
  `windows-chrome`: `Mozilla/5.0 (Windows NT 10.0; Win64; x64) ...
  Chrome/158.0.0.0 ...`。`navigator.userAgent` はヘッダ偽装では変わらない
  (JS 側は Linux のまま)。ユニットテスト 2 件追加 (プリセットの導出、
  リテラル/不正値の扱い)。
- 再確認結果 (Xvfb + CDP による DOM/動画状態の確認。すべて UA 偽装あり。
  TVer トップと Rチャンネルは偽装なしの対照実験も実施し、同じ結果だった):
  - NHK ONE: 「このブラウザでは再生できません」は出なくなった。代わりに
    アカウント登録モーダルが表示され、video 要素はソース無し・停止のまま。
    EME は NotSupportedError。再生不可 (ログインの壁 + DRM)。
  - Twitch: エラー #4000 のまま
    (「このビデオは利用できないか、このブラウザに対応していません」)。
    H.264 不足が原因で、UA では直らない。
  - TVer: トップのヒーロー動画は偽装あり/なしとも無し (時間帯による変動)。
    エピソードページでは「互換性のあるソースが見つかりませんでした」。
    EME は NotSupportedError。再生不可 (DRM)。
  - ABEMA: video 要素は MSE の blob ソース付きだが readyState 0 のまま、
    play() は AbortError。EME は NotSupportedError。再生不可 (DRM)。
    初回アンケートは今回は出なかった (Cookie で完了済みの模様)。
  - Rチャンネル: 「視聴する」でプレイヤーは読み込み中のスピナーのまま、
    video 要素ができない。偽装あり/なしで同じ。再生不可。
  - 結論: UA 偽装で直ったサイトはなかった。失敗の原因は DRM
    (TVer/ABEMA/NHK ONE) と H.264 不足 (Twitch、Rチャンネルもその可能性)
    で、Linux UA ブロックではない。残る対応は H.264 付き CEF のビルドと
    Widevine CDM 登録経路の確立 (別途の作業)。
- 回帰: 録画 ch27 TS のヘッドレス復号は 424 フレーム (従来通り)。
  YouTube Live (Big Buck Bunny 視聴ページ) は再生継続を確認
  (paused=false、t=14.8s、音声 48kHz 2ch)。ライブ ch27 は Xvfb GUI で
  15.0fps・ロック表示・映像あり (NHK G)。`cargo test --release` 8 件パス。

## isdbt-viewer をフォークして tv-viewer に (2026-12-15)

### 経緯
- isdbt-viewer をフォークし、CEF (Chromium Embedded Framework) を組み込んで
  インターネットTV・ライブ配信にも対応する tv-viewer を作った。
  同一アカウント内へのフォークは GitHub API で作れなかったため (フォーク API
  が元のリポジトリを返すだけだった)、新規リポジトリ
  `zeroshiki-muse/tv-viewer` を作り、isdbt-viewer の履歴 (aabc2fd まで)
  をそのまま push した。公開リポジトリ。
- パッケージ名・バイナリ名を `tv-viewer` に変更 (バージョン 0.2.0)。
  1seg 機能はそのまま残した。

### 変更
- CEF を `cef-rs` (`cef` クレート 158) で組み込み、オフスクリーン描画
  (windowless/OSR) で Web ページを egui のタイル内に表示する。
  CEF が描いた BGRA バッファをテクスチャに上げ、マウス/キーボード入力を
  CEF へ転送する。CEF のメッセージループは egui の logic() から
  `do_message_loop_work()` で回す (external message pump)。
- 音声は CefAudioHandler で PCM (ステレオ 48kHz を要求) を受け取り、
  1seg と同じ cpal 出力へ流す (必要に応じて線形補間でリサンプリング)。
  映像と音声の同期は Chromium 内で行われる (1seg の PTS スケジューラは使わない)。
- Web チャンネル 8つを `channels.toml` の `[[web]]` に追加:
  Rチャンネル、TVer、ABEMA、YouTube Live、NHK ONE、TBS FREE、
  ニコニコ生放送、Twitch。画面上部の「Web:」行から選ぶ。
- Widevine DRM: Chrome の Widevine CDM (4.10.3112.0) を
  `widevine-cdm-path` / `widevine-cdm-version` で CEF に渡す
  (スイッチ自体は CEF 158 では無視されることが判明。詳細は下記
  「検証」の DRM 項を参照)。
  `scripts/bundle_cef.sh` でバイナリの隣に束ねる (CDM はローカルから
  読み込むだけで、リポジトリには含めないし再配布もしない)。
- CEF ランタイムは `~/.local/share/cef` (または `CEF_PATH`) から使う。
  バイナリは `-rpath $ORIGIN` でリンクし、`scripts/bundle_cef.sh` で
  CEF ファイルをバイナリの隣に置けば `LD_LIBRARY_PATH` なしで動く。
  プロファイル (Cookie 等) は `~/.cache/tv-viewer/cef` に保存される。
- 1seg に切り替えると Web ページは `about:blank` に戻り、Web の音声は止まる。

### 検証 (2026-12-15)
- 1seg の回帰: 録画 ch27 TS のヘッドレス復号は 424 フレーム
  (従来通り、音声 663 フレーム、NHK携帯G・東京)。ライブ ch27 は
  Xvfb GUI で 15fps・ロック表示・映像あり。Web ↔ 1seg の切替は
  両方向とも動作。
- YouTube Live: 視聴ページ (Big Buck Bunny 4K) が映像+音声で再生。
  `web audio started: 48000Hz 2ch` をログで確認。タイル上の
  クリックで一時停止できることを確認 (入力転送の動作確認)。
  `/feed/live` は空のフィード (curl でも同じ。サーバ側の挙動)。
- Rチャンネル: トップページ表示可、`<video>` あり。視聴するクリックで
  全画面広告が出て、再生開始は実機での確認が必要。
- TVer: ページ表示可、トップの動画は再生 (paused=false)。
  番組の DRM 再生は未確認 (下記の DRM 項により再生不可と判断)。
- ABEMA: ページ表示可。初回アンケート (4ステップ) がプレイヤーを
  塞ぐ。DRM 再生は未確認 (同上)。
- NHK ONE: ページ表示可、初回同意フロー完了。ライブプレイヤーは
  「このブラウザでは再生できません」。EME 検査で
  `requestMediaKeySystemAccess('com.widevine.alpha')` が
  NotSupportedError で拒否される (L1 設定でも同じ)。
- TBS FREE: ページ表示可 (見逃し配信カタログ、動画なし)。
- ニコニコ生放送: ページ表示可 (ピックアップ番組一覧、動画なし)。
- Twitch: ページ表示可 (ライブ一覧)。注目配信のプレイヤーは
  エラー #4000 (H.264 なし、下記)。
- DRM (Widevine) は使えない。`widevine-cdm-path` にディレクトリでも
  ファイルでも EME は拒否される。実 Chrome 159 では同じ CDM ファイル
  (4.10.3112.0) で EME が解決することを確認済み。CEF 158 は同スイッチ
  を処理しない (文字列が libcef.so に無い)。cef-rs に CDM 登録 API は
  無い。プロファイル下 (`~/.cache/tv-viewer/cef/WidevineCdm/`) に
  コンポーネントを手で置いても、起動時に削除される (新規プロファイル
  でも同じ)。TVer / ABEMA / NHK ONE の DRM 保護ストリームは再生不可。
- コーデック: この CEF ビルドに H.264/AAC は無い
  (`canPlayType` H.264 は空、MSE H.264 は false。VP9/VP8/AV1 は
  probably)。Twitch の #4000 はこれが原因。
  H.264 付き CEF のビルドは未実施 (残課題)。
- 既知のバグと修正: (1) 二重ナビゲーションで ERR_ABORTED が出る問題は、
  ブラウザを `about:blank` で作ってから `load_url` する形に修正。
  (2) ヘッドレス/Xvfb でページが全く読み込まれない問題の原因は
  cookie 暗号化鍵の取得が D-Bus 経由の secret service でハングする
  ことだった。`--password-store=basic` を追加して解決
  (Chrome 単体でも同じ現象を確認)。
  (3) 広告 iframe の読込エラーが状態行に残る問題は、メイン
  フレーム以外のエラーを無視し、ナビゲーション開始・完了時に
  状態を消す形に修正。
- 実機での確認が残る: 各サービスの実際の視聴、DRM 番組の挙動、
  音声の聞こえ方、Rチャンネルの広告越しの再生開始、ABEMA の
  アンケート完了後の再生、TVer の番組再生。

## 主音声/副音声の切り替え (2026-12-15)

### 調査
- 二重音声の番組で主音声と副音声が同時に流れる。録画TSを調べると、音声は
  1本のステレオ AAC ストリーム (48kHz、PID 0x583、PMT に音声は1ストリームのみ)
  で、主音声/副音声はその2チャンネル (デュアルモノ) であることが分かった。
  録画9ch分の L/R 相関は 0.90〜1.00 (単声・ステレオ番組のみで、二重音声番組は
  含まれていなかった)。PMT に音声コンポーネント記述子 (0xC4) はなく、
  二重音声のシグナリングは PMT にはない。
- よって実装は PID 選択ではなく、ステレオ2チャンネルの振り分けとした。
  主音声 = ch 0、副音声 = ch 1 (ISDB のデュアルモノの慣例)。

### 変更
- 画面上部に「音声: 主音声 / 副音声 / ステレオ」のラジオボタンを追加。
  主音声は ch 0 を両耳へ、副音声は ch 1 を両耳へ、ステレオはそのまま再生する。
  切り替えは再起動なしで次の音声チャンクから反映される。
- 選択は `channels.toml` の `audio_mode` ("stereo" 既定 / "main" / "sub")
  に保存され、次回起動時にも使われる。保存時は `audio_mode` 行だけを書き換え、
  ファイルの他の部分 (コメント含む) は変えない。

### 検証 (2026-12-15)
- ユニットテスト (`cargo test`): 合成ステレオフレームで主音声のみ/副音声のみ/
  ステレオの出力が意図通りになることを確認 (2件パス)。
- 録画 ch27 TS のヘッドレス復号: 424 フレーム (従来通り)。
- Xvfb 下の GUI: ラジオボタンを3つともクリックして切り替えを確認 (ログに
  `audio mode -> main/sub/stereo`、channels.toml の保存を確認)。再起動後も
  副音声の選択が残ることを確認 (永続化)。切り替え中もライブ ch27 の表示は
  15fps で継続し、クラッシュなし。最後にステレオに戻した。
- 実機での聴覚確認 (主音声/副音声が正しく聞き分けられるか、左右が逆でないか)
  は未実施。耳での確認が必要。

## ライブ受信を gr-isdbt-jp の rx1seg に切り替え (2026-12-15)

### 変更
- ライブ受信部を Python フローグラフ (`scripts/rx1seg_live.py` を子プロセスで起動、PYTHONPATH/LD_LIBRARY_PATH を指定) から、gr-isdbt-jp の C++ スタンドアロン `rx1seg` の起動に切り替えた (`receiver.rs` の `GrIsdbtReceiver` → `Rx1segReceiver`)。
- `rx1seg` の探索順: `ISDBT_RX1SEG` → `PATH` 中の `rx1seg` (gr-isdbt-jp 1.1 の .deb は `/usr/bin/rx1seg`) → 実行ファイル相対の `../gr-isdbt-jp/build/apps/rx1seg` / `gr-isdbt-jp/build/apps/rx1seg` → カレント相対の同パス。`ISDBT_GRISDBT_BUILD` は不要になった。
- TMCC ロック検出を、子プロセス stdout の `TMCC OK` 監視 (ラッチ式) から `RX1SEG LOCKED` / `RX1SEG UNLOCKED` 行の監視 (現在状態を反映) に切り替えた。
- `scripts/rx1seg_live.py` はリポジトリに残してあるが、既定の受信経路としては使われなくなった。

### 検証 (2026-12-15)
- 録画 ch27 TS のヘッドレス復号: 424 フレーム (従来通り)。
- ライブ ch27 25 秒: 6,637 パケット、同期率 100%、locked=true。`/usr/bin/rx1seg` (1.1-1 の .deb) を使用。
- Xvfb 下の GUI: ch27 表示 (15fps、●ロック)、ch27→ch25 切替 (日テレ表示、●ロック)、ch27→ch26 切替は受信開始するが映像なし・同期中のまま — ch26 (NHK E) は深夜帯の放送休止中で信号自体がないため (スペクトル確認済み)。切替の不具合ではない。

## 公開 (2026-12-15)

GitHub (zeroshiki-muse/isdbt-viewer) に最初のコミットとして公開した。
履歴は 1 コミットに潰した (`f281f56` "Initial commit: real-time 1seg (ISDB-T) viewer in Rust")。

## 音声ズレ (秒単位) の修正 (2026-12-14)

### 症状
映像はスムーズ (15fps) だが、音声が映像と数秒ズレて聞こえる
(別のシーンの音が聞こえる)。ログの表示時残差は平均 +5ms なのに
体感と食い違う。

### 原因 (測定で特定)
起動リベース (`9dec230` で導入) がクロックの原点を最初の映像 PTS
(V0) にしていたが、リベース後に数えられる音声は最初の音声 PTS
(A0) から始まる。映像より前の音声 (V0−A0 ≈ 3.4 秒) が、最初の
フレーム表示と同時にスキップ条件 (`shown == 0`) が閉じるため
スキップされずにカウントされ、クロックを音声より約 3.4 秒先行
させた。映像はそのクロックに合わせて表示されるため、映像が
聞こえる音声より約 3.4 秒先行した。ログ残差 (映像 PTS − クロック)
は両方が同じ誤ったクロック基準のため +5ms と出て、聞こえる音声
とのズレを測っていなかった。
検証: 起動直後の gui-stats で会計が閉じることを確認
(`fwd = popped + dropped + queue + backlog`、誤差 1 チャンク以内)。
キューの先頭 (これから聞こえる音声) の PTS は
`A0 + (popped+dropped)/96000` で、クロックより 3.3〜3.5 秒遅れて
いた (リベースのスキュー 3.43 秒と一致)。
**cap-dropped を消費済みとして数えるのは正しい** (否定された仮説):
ドロップした分だけ聞こえる音声もジャンプするため、数えないと
クロックが聞こえる音声より最大 15 秒遅れる。popped のみで測る
`heard_task` は、キューの先頭より約 12 秒遅れており、聞こえる
音声の指標として誤り。TS 自体の A/V PTS ズレはなし
(ffprobe で音声−映像 PTS 差 +0.000 秒)。出力経路の遅延は
cpal 21ms + PipeWire 10.7ms + トンネル FIFO 上限 0.34 秒で、
秒単位のズレの説明にはならない。ドリフトなし
(`clock_minus_heard` は定数)。

### 修正
- `app.rs`: 起動リベースを廃止。クロックの原点は最初の音声 PTS
  (A0) のままにし、最初の映像フレーム到着時にキュー内の映像前
  音声を `discard_front()` で破棄してカウントする (クロックを V0
  まで早送り)。映像前の音声チャンクのスキップは `shown == 0` 条件
  を外し、映像 PTS 未満のチャンクは常にスキップしてカウントする
  (音声 PTS は単調なので、V0 を過ぎれば中盤で発火しない)。
- `audio.rs`: `discard_front(samples)` を追加。キュー先頭を指定
  サンプル数だけ破棄し、消費済みとして数える。`clear()` と違い
  クロックカウンタをリセットしない。
- `main.rs`: `--sync-log` のスキップも同じ条件に統一。
- `player.rs`: スケジューラの `max_pending` を 16 → 64 に拡大。
  クロックが正しくなるとスケジューラが実時間ペースで映像を出す
  ため、実時間より先行するデコーダの出力を吸収できず、プレイヤー
  が背圧で約 3fps を落としていた (表示が約 12fps に低下)。
  64 (~4 秒分) で吸収し、表示 15fps・破棄 0 に回復。
  (旧リベースはクロックを 3.4 秒先行させて映像を即時表示していた
  ため、この背圧が表面化しなかった。)

### 修正後の測定 (デスクトップ環境 :1)
| 条件 | 表示 / 5 秒 | 破棄 | front_pts − clock | shown − clock |
| --- | --- | --- | --- | --- |
| ソフトウェア ch27 | +75 (15fps) | 起動時のみ、以後 +0 | +0.04〜+0.06 秒 | −0.01〜−0.03 秒 |
| VA-API ch27 | +75 (15fps) | 0 | +0.04〜+0.05 秒 | −0.02 秒 |
| Xvfb ライブ ch27 | +75 | 起動時のみ | +0.04 秒 | −0.02 秒 |

`--sync-log` (60 秒): ch26・ch27 とも残差 平均 +0.004 秒、
p95 +0.010 秒、ドリフト +0.003 秒。体感のズレは 3.4 秒 →
約 50ms (出力遅延を差し引くとさらに小さい) に解消。
`--audio-delay-ms` は秒単位のズレの修正には使わないこと。
残差が数十 ms 残る場合のみ、微調整に使う
(正の値で映像を遅らせる。例: 音が映像より 100ms 早く聞こえる
場合は `--audio-delay-ms 100`)。

## 途切れ途切れの再生修正 (2026-12-14)

A/V 同期修正 (下記) の直後、デスクトップ環境で「同期は直ったが映像・音声が
途切れ途切れになる」ことが確認された。ソフトウェア・VA-API の両方で発生するため
復号速度ではなく、同期まわりの詰まりが原因だった。ヘッドレスの計測では
スケジューラ自体は正常 (表示間隔 平均 66.8ms、破棄 0) で、受信も正常
(20 秒で 5,190 パケット、sync 100%) だった。デスクトップ環境 (:1) での GUI
診断 (RUST_LOG=info、5 秒ごとの gui-stats) で 2 つの原因を特定した。

### 原因 1: 復号スレッドが映像チャンネルでブロックし、音声が止まる

復号スレッドは映像・音声パケットを 1 スレッドで順に処理する。映像
フレームは容量 16 のブロッキングチャンネルで GUI へ送っていた。
スケジューラは最大 8 枚までしか溜められないため、復号が自然に
0.55 秒ほど先行すると GUI が受け取りを止め、復号スレッドが映像送信で
ブロックして音声パケットを処理できなくなった。結果、cpal のキューが
空になり音声クロックが 0.23 倍速でしか進まず、映像は ~3fps のバースト
表示になった (修正前: 5 秒あたり表示 +13〜17 枚、クロックは 5 秒で
1.18 秒しか進まず、audio_q はほぼ 0)。同期修正前はフレームを即表示
していたためチャンネルが詰まらず、この問題は出なかった。

### 原因 2: 起動バーストで捨てた音声をクロックに数えず、11〜13 秒遅れる

復号は起動時に ~10 秒ぶんのプローブ・バッファを 2 倍速で吐き出す。
音声キューは上限 2 秒で、それを超えた ~15 秒ぶんの音声を破棄していたが、
破棄したぶんを消費済みとして数えていなかったため、音声クロックが
実際に聞こえている音声より ~15 秒遅れた。映像 PTS はその 11〜13 秒
先にあり、スケジューラは待っては ~29 枚をバースト表示し、~15 秒待つ、
を繰り返した (front_pts − clock ≈ 12.78 秒、dec_dropped が 221→496
へ増加、全体の 78% を破棄)。

### 対策

- `player.rs`: 映像フレームの送信をノンブロッキング `try_send()` に
  変更 (満杯時は破棄して `PlayerStats.dropped` に数える)。
  `VideoScheduler::max_pending` を 8 → 16 に拡大 (復号の自然な
  0.55 秒の先行を吸収)。`pending_len()` / `front_pts()` を追加。
- `app.rs`: 再描画の予約下限を 33ms → 16ms (最大 60Hz 再描画)。
  GUI の映像チャンネルを 16 → 32 に拡大。**起動リベース**:
  最初の映像フレーム到着時に音声クロックとのズレが 0.3 秒を超えたら
  `audio.clear()` し、`audio_origin` を最初の映像 PTS に合わせる
  (従来の `skip_frames` 方式は廃止)。gui-stats 計測 (5 秒ごと、
  info レベル) を常設の診断として残した。
- `audio.rs`: キュー上限で破棄したサンプルも消費済みとして数える
  (`dropped_samples()` を追加)。`clear()` は破棄カウンタもリセット。
- `main.rs`: `--sync-log` とライブ復号のサマリに `dropped=` を表示。
  sync-log のシミュレーションでも上限破棄を消費済みとして数える。

### 修正後の測定 (デスクトップ環境 :1、RUST_LOG=info、50 秒)

| 条件 | 表示 / 5 秒 | 起動後の破棄 | front_pts − clock | クロック進行 |
| --- | --- | --- | --- | --- |
| ソフトウェア ch27 | +62, +75, +75, +75, +75 | 起動時 +105 のみ、以後 +0 | ~57ms | 5.0 秒 / 5 秒 |
| VA-API ch27 | +67, +75, +75, +75, +75 | 起動時 +181 のみ、以後 +0 | ~64ms | 5.0 秒 / 5 秒 |

修正前は表示 +13〜17 / 5 秒 (~3fps)、クロック 1.18 秒 / 5 秒、
front_pts − clock ≈ 12.78 秒。同期は維持されている (表示時残差
平均 +0.005 秒、p95 +0.010 秒、ドリフト 0)。

### テスト

- `--sync-log ch27 60`: 定常区間 (中・後半) の残差は平均 +0.005 秒、
  最大 +0.010 秒、50ms 超は 0 件。起動直後 (壁時計 15.8〜24.6 秒)
  に 41 件の 50ms 超残差と破棄 175 が出るが、これは起動キャッチアップ
  (GUI でも起動時に +105〜+181 破棄し、以後 0) で、ライブ追従のための
  正常な動作。表示間隔は中央値 70ms。
- `--live-decode ch27 20`: ソフトウェア 562 フレーム・VA-API 433
  フレーム、破棄 0、ロックあり、CPU はいずれも 1 コアの 2%。
- `--play-file` 録画 TS: 424 フレーム (変更前と同一)。
- SPS/PPS 抜き再現 TS (`/tmp/repro-nopps.ts`): abort せず 154 フレーム
  回復 (変更前と同一)。
- GUI (Xvfb): ライブ ch27 再生、ch27→ch26 切替を確認。切替後も
  表示 +75〜+76 / 5 秒、破棄 +0。Xvfb では描画 (~3fps) が律速で
  画面はカクカクに見えるが、スケジューラの表示ペースは 15fps。
  ch26 切替時に状態行が `0.0fps` と出ることがある (プローブが
  フレームレートを取り逃した既知の表示のみの問題。映像は 15fps)。

## A/V 同期 (2026-12-14)

デスクトップ環境で映像と音声のズレが目立つことが確認され、音声を
マスタークロックとする PTS スケジューリングに変えた。

### 修正前の測定 (ch27 ライブ 60 秒、`--sync-log`)

表示中の映像フレームの PTS と再生中の音声の PTS の差は、平均 +17.6 秒、
中央値 +20.3 秒、最大 +20.7 秒。起動後の 10〜30 秒で +4 秒から +20 秒へ
広がり、その後は横ばい。つまり**一定のオフセット (~20 秒) であり、
定常的なドリフトではない**。

原因: 起動・ロック・プローブの 10〜25 秒の間に TS がバッファに溜まり、
復号が実時間より速く追いつくバースト (20〜30 秒の区間に 342 フレーム)
で映像が先行する。一方、音声は cpal が実時間で消費するため 1 倍速で
しか進まず、2 秒上限のキューで頭打ちになる。映像を「復号した順に即
表示」していた v1 では、この差がそのまま残った。起動時の映像・音声
の PTS 差も 2.8 秒あった (映像は IDR を待つため遅れて始まる)。

### 方式

- 音声マスタークロック: cpal のコールバックが実際に消費した
  サンプル数から音声クロックを作る (`audio.rs`: `consumed_samples`。
  cpal 0.18.2 に公開のストリーム時刻 API はない)。無音 (アンダーラン)
  はクロックを進めない。
- 映像は PTS でスケジューリング (`player.rs`: `VideoScheduler`):
  音声クロックがフレームの PTS に達したら表示する。150ms 以上遅れた
  フレームは破棄し、早いフレームは待つ。表示タイミングは egui の
  描画ループに合わせ、次フレームまでの時間で再描画を予約する
  (`request_repaint_after`、1〜33ms)。
- 開始時・切替時はクロックをリセットする。起動時は最初の映像フレーム
  の PTS が音声の開始点より 0.3 秒以上後なら、そのぶん音声キューを
  スキップする (起動スキップ)。映像より前の音声チャンクも破棄して
  クロックを早送りする。
- ドリフト吸収: 周期的な再同期はフレームのドロップ/表示で行う
  (上記の遅延破棄)。音声リサンプルのレート微調整は採用していない
  (60 秒の測定でドリフトは 0 だったため、不要と判断)。
- 音声クロックが止まった場合のフォールバック: 音声デバイスが
  消費を止めると (ヘッドレス環境など)、1 秒以上クロックが進まない
  ことを検出して壁時計ペースに切り替える。音声クロックが再開すれば
  そちらに戻る。これがないと、音声が出ない環境で映像が完全に
  止まってしまう。
- 固定オフセットの微調整: `--audio-delay-ms N` (または
  `channels.toml` の `audio_delay_ms`) で音声遅延を指定できる。
  既定は 0。デスクトップの音声出力遅延に合わせて調整する。
- イベントチャンネルはプレイヤーごとに新規作成する
  (`app.rs`: `start_player`)。旧プレイヤーの遅れて届く Finished
  (EOF) が新チャンネルの状態を壊して映像を止める不具合があったため
  (切替テストで再現・修正)。旧プレイヤーの送信は失敗して
  スレッドが終了する。停止時はキューも掃き出す。

### 修正後の測定 (`--sync-log`、表示時の映像 PTS − 音声 PTS)

| 条件 | 平均 | 中央値 | p95 | 最大 | ドリフト |
| --- | --- | --- | --- | --- | --- |
| ソフトウェア復号 ch27 60 秒 | +0.005 秒 | +0.005 秒 | +0.009 秒 | +0.010 秒 | 0.000 秒 |
| VA-API ch27 30 秒 | +0.005 秒 | +0.005 秒 | +0.010 秒 | +0.010 秒 | 0.000 秒 |

目標 ±50ms に対して余裕がある。表示 899 / 破棄 0 (ソフトウェア
60 秒)、表示 449 / 破棄 0 (VA-API 30 秒)。修正前は +20.3 秒の
オフセットだった。

### ファイル再生

PTS スケジューリングの副次効果で、ファイル再生も実時間ペースになる
(v1 は速送りだった)。Xvfb のようなソフトウェア描画の環境では
描画速度 (~3fps) が律速になり遅く見えるが、フレームの破棄はなく
順番通り再生される。デスクトップ環境での実時間ペースは未確認。

### テスト

- `--sync-log ch27 60` (ソフトウェア) / `30` (VA-API): 上記の数値。
- `--play-file` 録画 TS: ソフトウェア・VA-API ともに 424 フレーム復号。
- `--live-decode ch27 20`: ソフトウェア 575 フレーム、VA-API 547 フレーム。
- SPS/PPS 抜き再現 TS (`/tmp/repro-nopps.ts`): ソフトウェア・VA-API
  ともに abort せず 154 フレーム回復。
- GUI (Xvfb): ライブ ch27 再生、ch27→ch26→ch27 の切替、ファイル再生
  を確認。切替後に映像が止まる不具合 (上記の旧 Finished) を修正済み。

## VA-API ハードウェア復号の追加 (2026-12-14)

Haswell iGPU の VA-API で H.264 復号できるようにした (ドライバ Intel i965 2.4.1、
`VAProfileH264ConstrainedBaseline/Main/High` の VLD に対応)。
`--hwaccel vaapi` または `channels.toml` の `hwaccel = "vaapi"` で有効化。
既定はソフトウェア復号。

実装は `src/vaapi.rs` (ffmpeg-next に安全な hwaccel API がないため
`ffmpeg::ffi` 経由で `av_hwdevice_ctx_create` + `get_format` コールバック
を設定し、復号したハードウェアフレームを `av_hwframe_transfer_data` で
システムメモリにダウンロードしてから swscale へ渡す)。
ハードウェアフレームを swscale に直接渡すことはない。

実測 (ライブ復号 20 秒): ソフトウェア 0.71 秒 CPU / 33.4 秒壁時間、
VA-API 1.14 秒 CPU / 44.3 秒壁時間 (1 コアの 2% / 3%)。
1seg (320x180) では CPU 使用率の差はほとんどない (復号そのものが軽く、
全体は demux・受信側が支配的)。フルセグ (1920x1080) や弱い CPU で
効いてくる想定。

Xvfb 上の GUI でも VA-API は使える (render ノードを直接使うため)。
2026-12-14 に Xvfb でライブ ch27・ch26 切替を確認済み。

## クラッシュ修正 (2026-12-14): 未確定の映像パラメータでの swscale アサーション

症状: デスクトップ環境で 1 度だけ、起動直後に `中止 (コアダンプ)` で落ちた
(当時のクラッシュログはレポジトリ外に保管)。最後の行:

```
[mpegts @ ...] Could not find codec parameters for stream 1 (Video: h264, none): unspecified size
Assertion desc failed at src/libswscale/swscale_internal.h:758
```

原因: ライブ FIFO 入力のプローブ窓が小さい (probesize 524288 /
analyzeduration 2000000) ため、運悪くその窓に IDR (SPS/PPS 付き
キーフレーム) が入らないと、映像ストリームの幅・高さ・ピクセル形式が
未確定のままになる。その状態で `Context::get` に `AV_PIX_FMT_NONE` /
0x0 を渡すと libswscale 内のアサーションでプロセス全体が SIGABRT する。

修正 (`src/player.rs`): スケーラとリサンプラを、ストリームを開いた直後
ではなく、最初の *復号済みフレーム* から遅延生成する (復号済みフレーム
は必ず有効なパラメータを持つ)。寸法・形式が変わったら作り直す。
未確定パラメータのフレームは破棄する。StreamInfo も最初の有効フレーム
で送る。プローブ窓は広げていない (起動が遅くなるため)。

再現テスト (確定的): `scripts/strip_sps_pps.py` が録画 ch27 TS の
先頭 4500 パケット (~17 秒) の映像 PID から SPS/PPS の NAL を消す
(長さは変えず 0x00 で埋める)。これを FIFO 経由で `--play-file` に
読ませると、修正前は exit 134 (上記アサーション)、修正後は exit 0 で
SPS/PPS の再開後に映像が回復し、154 フレーム復号される。

```sh
python3 scripts/strip_sps_pps.py <録画TSファイル> /tmp/repro-nopps.ts 4500
mkfifo /tmp/repro.fifo
cat /tmp/repro-nopps.ts > /tmp/repro.fifo &
./target/release/isdbt-viewer --play-file /tmp/repro.fifo --png-out /tmp/repro.png
```
