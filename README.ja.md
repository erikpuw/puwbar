<p align="center">
  <img src="assets/puwbar.png" width="96" alt="PuwBar のアイコン">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Windows 11 のためのガラスのタスクバー。</b></p>

<p align="center">
  Windows のタスクバーを浮かぶガラスに変え、スタート、クイック設定、メニューも同じ見た目に揃えます。<br>
  無料のオープンソースで、インストーラーは 1 MB 未満です。
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <b>日本語</b> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=%E6%9C%80%E6%96%B0%E7%89%88" alt="最新版" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="並んだ 2 つのデスクトップ、左は Liquid Glass、右はガラスなし: タスクバーの後ろでページがスクロールし、続いてクイック設定とカレンダーが開く"></p>

<p align="center"><sub>同じタスクバーの 2 つの見た目です。左は <b>Liquid Glass</b>、右はガラスなし（<b>Windows 11</b> スタイル）。<b>設定 → 外観</b>で切り替えられます。</sub></p>

> **ダウンロードは必ず作者の配布元から。** PuwBar を公開しているのは [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar) だけです。ほかのサイトのファイルは改変されている可能性があります。

[インストール](#インストール) · [ガラス](#ガラス) · [7 種類のスタイル](#7-種類のスタイル) · [メニューもガラスに](#メニューもガラスに) · [システムトレイ](#システムトレイ) · [ウィジェット](#ウィジェット) · [知っておきたいこと](#知っておきたいこと) · [ビルド](#ビルド)

## インストール

1. [最新版](https://github.com/erikpuw/puwbar/releases/latest)から `puwbar-setup-v*-x64.exe` をダウンロードして実行します。
2. システムトレイの PuwBar アイコンをクリックして**設定**を開きます。

Windows 11 (x64) が必要です。タスクバーの見た目を変える Windhawk の Mod を使っている場合は、競合するため先に無効にしてください。

## ガラス

標準の**フローティングすりガラス**は、タスクバーの後ろにあるものをぼかします。**Liquid Glass** はさらにレンズのように縁で背景を曲げ、ポインターが近づくと枠が光り、クリックすると波紋が広がります。幅の広いガラスほど厚く見え、枠の光は背景や動きに合わせて向きが変わります。Windows の透明効果をオフにすると、Liquid Glass は単色になります。

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="タスクバーの拡大図: 濃い緑の帯が、左のすりガラスの下ではやわらかくぼけ、右の Liquid Glass の縁では曲がる"></p>

暗さ、ぼかし、カラーモード（システム、ライト、ダーク）は、タスクバーとメニューで別々に設定できます。

## 7 種類のスタイル

**設定 → 外観**で選ぶと、すぐに切り替わります。

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Liquid Glass スタイル"><br><b>Liquid Glass</b><br>縁が背景を曲げ、その色を映します。メインモニターにのみ表示され、一部の画面録画ソフトでは録画できません。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="フローティングすりガラス スタイル"><br><b>フローティングすりガラス（標準）</b><br>軽いぼかしに、やわらかな影とほのかな光沢。</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="クリアガラス スタイル"><br><b>クリアガラス</b><br>背景はくっきりしたまま、ガラスの枠だけが付きます。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="フラットすりガラス スタイル"><br><b>フラットすりガラス</b><br>ぼかしに細い枠と細い影。</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="リフレクション スタイル"><br><b>リフレクション</b><br>背景も枠もなく、アイコンが下に映り込みます。</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="完全に透明 スタイル"><br><b>完全に透明</b><br>標準のタスクバーから背景と境界線を取り除いたもの。</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Windows 11 スタイル"><br><b>Windows 11</b><br>ガラスなし。Windows の色のまま角丸に。</td>
</tr>
</table>

## メニューもガラスに

メニューやパネルもすりガラスにできます。**設定 → ガラスの適用先**で個別にオン／オフを切り替えられます。

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="ガラスのスタートメニュー"><br><b>スタートメニュー</b>と検索</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="ガラスのクイック設定"><br><b>クイック設定</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="ガラスのカレンダー"><br><b>通知</b>と<b>カレンダー</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="ガラスのジャンプリスト"><br><b>ジャンプリスト</b>、右クリックメニュー、ツールヒント、ウィンドウのプレビュー</td>
</tr>
</table>

## システムトレイ

トレイをタスクバーに統合する、グループに分割する、またはその両方ができます。

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="上: アプリとトレイを 1 本に統合。下: 同じバーをグループに分割"></p>

<p align="center"><sub>上: 統合。下: 統合して分割。</sub></p>

## ウィジェット

タスクバーの横で CPU、メモリ、ネットワーク、GPU の使用状況と各ドライブの空き容量を確認できます。CPU、RAM、ネットワーク、GPU をクリックすると詳細ポップアップが開き、閉じるとメモリを解放します。

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="タスクバーのウィジェットと上に開いた Liquid Glass の CPU 詳細ポップアップ"></p>

<p align="center"><sub>円形リングと Liquid Glass の CPU 詳細ポップアップ。</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="4 つのコンパクト表示: 円形リング、四角リング、四角数字、円形数字"></p>

<p align="center"><sub>上から円形リング、四角リング、四角数字、円形数字です。<b>設定 → ウィジェット</b>でコンパクト表示をオフにすると従来の横並びテキストに戻ります。</sub></p>

## 知っておきたいこと

| | |
|---|---|
| **軽量** | メモリ使用量はごくわずかで、待機中は CPU をほとんど使いません。 |
| **Windows の機能** | トレイアイコン、隠れているアイコン、右クリックメニュー、スタート、ウィンドウのプレビューは普段どおり使えます。 |
| **位置** | Windows の設定に従います。画面のどの端でも、左揃えでも中央揃えでも使えます。 |
| **ウィジェット** | CPU、メモリ、ネットワーク、GPU の使用状況と各ドライブの空き容量をタスクバー横のガラスに表示します。項目ごとに別のガラスになります。初期設定はオフです。**設定 → ウィジェット** で個別にオンにできます。タスクバーに空きがなくなると 1 つずつ隠れます。画面の左右の端にあるときも隠れます。 |
| **言語** | ベトナム語、英語、簡体字中国語、日本語、韓国語、タイ語、スペイン語、ポルトガル語、ドイツ語、ロシア語、フランス語。新規インストール時は Windows の表示言語で始まり、**設定 → システム**で切り替えられます。 |
| **Windows と同時に起動** | サインイン直後に起動できるよう、管理者の許可を一度だけ求めます。許可しなくても、少し遅れて自動で起動します。 |
| **終了** | トレイアイコンを右クリックして **PuwBar を終了**を選ぶと、標準のタスクバーに戻ります。アイコンを操作できないときは `Ctrl+Alt+Shift+X` を押してください。 |
| **自動復帰** | PuwBar がクラッシュすると、標準のタスクバーに戻り、PuwBar が自動で再起動します。起動後 1 分以内のクラッシュでは再起動しません。 |
| **アンインストール** | Windows の設定で**インストールされているアプリ**を開き、PuwBar を削除します。 |

PuwBar は実行中、Windows エクスプローラーの内部で動作します。Windows のファイルを置き換えることはありません。

## ビルド

Windows 11 (x64)、Rust stable、MSVC Build Tools、Windows SDK `10.0.26100.0` 以降が必要です。

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

インストーラーは `dist\puwbar-setup-v<version>-x64.exe` に出力されます。

## コントリビューター

PuwBar の改善に協力してくれた皆さんに感謝します。

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributors" />
</a>

## 支援

PuwBar を気に入っていただけたら、コーヒーを 1 杯おごってください: [paypal.me/erikpuw](https://paypal.me/erikpuw)

## ライセンス

[MIT](LICENSE)

<sub>画像はサンプルアイコンを使ったイメージです。お使いのアプリのアイコンは変わりません。</sub>
