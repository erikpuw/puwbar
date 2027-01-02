<p align="center">
  <img src="assets/puwbar.png" width="96" alt="PuwBar-Symbol">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Eine Glas-Taskleiste für Windows 11.</b></p>

<p align="center">
  Verwandelt die Windows-Taskleiste in schwebendes Glas, passend dazu Startmenü, Schnelleinstellungen und Menüs.<br>
  Kostenlos und Open Source. Das Installationsprogramm ist unter 1 MB groß.
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <b>Deutsch</b> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=Neueste" alt="Neueste Version" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="Zwei Desktops nebeneinander, Liquid Glass links und ohne Glas rechts: Eine Seite scrollt hinter der Taskleiste, dann öffnen sich Schnelleinstellungen und Kalender"></p>

<p align="center"><sub>Dieselbe Taskleiste in zwei Stilen: links <b>Liquid Glass</b>, rechts ohne Glas (Stil <b>Windows 11</b>). Wechsel unter <b>Einstellungen → Aussehen</b>.</sub></p>

> **Nur von der Quelle des Autors laden.** PuwBar erscheint ausschließlich auf [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Kopien von anderen Seiten können verändert sein.

[Installieren](#installieren) · [Glas](#glas) · [Sieben Stile](#sieben-stile) · [Passendes Glas](#passendes-glas) · [Infobereich](#infobereich) · [Widgets](#widgets) · [Gut zu wissen](#gut-zu-wissen) · [Erstellen](#erstellen)

## Installieren

1. Lade `puwbar-setup-v*-x64.exe` von der [neuesten Version](https://github.com/erikpuw/puwbar/releases/latest) herunter und starte die Datei.
2. Klicke auf das PuwBar-Symbol im Infobereich, um die **Einstellungen** zu öffnen.

Erfordert Windows 11 (x64). Wenn du eine Windhawk-Mod für die Taskleiste nutzt, schalte sie vorher aus, um Konflikte zu vermeiden.

## Glas

Der Standardstil **Schwebendes Milchglas** zeichnet alles hinter der Taskleiste weich. **Liquid Glass** bricht den Hintergrund zusätzlich am Rand wie eine Linse, beleuchtet den Rand nahe am Zeiger und wellt sich beim Klick. Breitere Flächen wirken dicker, und der Glanz am Rand folgt Hintergrund und Bewegung. Schaltest du Transparenzeffekte in Windows aus, wird Liquid Glass zu einer Vollfarbe.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="Nahaufnahme der Leiste: Ein dunkelgrüner Streifen wird links unter Milchglas weich und bricht sich rechts am Rand von Liquid Glass"></p>

Dunkelheit, Weichzeichnung und Ton (System, Hell oder Dunkel) lassen sich für Taskleiste und Menüs getrennt einstellen.

## Sieben Stile

Wähle einen unter **Einstellungen → Aussehen**. Die Änderung greift sofort.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Stil Liquid Glass"><br><b>Liquid Glass</b><br>Die Ränder brechen den Hintergrund und nehmen seine Farben auf. Nur auf dem Hauptmonitor sichtbar, und manche Bildschirmrekorder nehmen es nicht auf.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="Stil Schwebendes Milchglas"><br><b>Schwebendes Milchglas (Standard)</b><br>Leichte Weichzeichnung mit sanftem Schatten und dezentem Glanz.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="Stil Kristallklar"><br><b>Kristallklar</b><br>Der Hintergrund bleibt scharf unter einem Glasrand.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="Stil Flaches Milchglas"><br><b>Flaches Milchglas</b><br>Weichzeichnung mit feinem Rand und leichtem Schatten.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="Stil Spiegelung"><br><b>Spiegelung</b><br>Ohne Hintergrund und Rand. Symbole spiegeln sich darunter.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="Stil Vollständig transparent"><br><b>Vollständig transparent</b><br>Die native Taskleiste ohne Hintergrund und Trennlinie.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Stil Windows 11"><br><b>Windows 11</b><br>Ohne Glas. Die Windows-Farbe mit abgerundeten Ecken.</td>
</tr>
</table>

## Passendes Glas

Menüs und Felder können ebenfalls Milchglas nutzen. Schalte jedes einzelne unter **Einstellungen → Glasflächen** ein oder aus.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="Startmenü in Glas"><br><b>Startmenü</b> und Suche</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="Schnelleinstellungen in Glas"><br><b>Schnelleinstellungen</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="Kalender in Glas"><br><b>Benachrichtigungen</b> und <b>Kalender</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="Sprungliste in Glas"><br><b>Sprunglisten</b>, Kontextmenüs, QuickInfos und Fenstervorschau</td>
</tr>
</table>

## Infobereich

Binde den Infobereich in die Taskleiste ein, teile ihn in Gruppen oder kombiniere beides.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="Oben: Apps und Infobereich in einer Leiste vereint. Unten: dieselbe Leiste in Gruppen geteilt"></p>

<p align="center"><sub>Oben: vereint. Unten: vereint und in Gruppen geteilt.</sub></p>

## Widgets

Behalte CPU, Speicher, Netzwerk, Grafik und freien Speicherplatz neben der Taskleiste im Blick. Klicke auf CPU, RAM, Netzwerk oder Grafik für Details; beim Schließen gibt PuwBar den Speicher wieder frei.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="Taskleisten-Widgets mit geöffnetem Liquid-Glass-CPU-Detailfenster darüber"></p>

<p align="center"><sub>Kompakte runde Ringe mit geöffnetem Liquid-Glass-CPU-Detailfenster.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="Vier kompakte Widget-Stile untereinander: runder Ring, quadratischer Ring, Quadrat minimal und Kreis minimal"></p>

<p align="center"><sub>Von oben nach unten: runder Ring, quadratischer Ring, Quadrat minimal und Kreis minimal. Schalte Kompakter Stil unter <b>Einstellungen → Widgets</b> aus, um zur klassischen Textzeile zurückzukehren.</sub></p>

## Gut zu wissen

| | |
|---|---|
| **Leichtgewichtig** | Braucht wenig Speicher und im Leerlauf fast keine CPU. |
| **Windows-Funktionen** | Symbole im Infobereich, ausgeblendete Symbole, Kontextmenüs, Start und Fenstervorschau funktionieren wie gewohnt. |
| **Position** | Folgt den Windows-Einstellungen an jeder Bildschirmkante, linksbündig oder zentriert. |
| **Widgets** | Zeigt Prozessor-, Speicher-, Netzwerk- und Grafikauslastung sowie freien Speicherplatz auf eigenen Glasflächen neben der Taskleiste. Klicke auf CPU, RAM, Netzwerk oder Grafik für Top-Apps oder Live-Werte; PuwBar gibt den Speicher beim Schließen frei. Standardmäßig aus. Aktiviere jedes Widget unter **Einstellungen → Widgets**. Bei Platzmangel blenden sich die Flächen einzeln aus. Am linken oder rechten Bildschirmrand werden sie ebenfalls ausgeblendet. |
| **Sprachen** | Vietnamesisch, Englisch, Chinesisch (vereinfacht), Japanisch, Koreanisch, Thailändisch, Spanisch, Portugiesisch, Deutsch, Russisch und Französisch. Bei Neuinstallation gilt deine Windows-Sprache. Wechsel unter **Einstellungen → System**. |
| **Mit Windows starten** | Fragt einmalig nach Admin-Rechten, damit PuwBar sofort beim Anmelden startet. Wenn du ablehnst, startet es trotzdem, nur etwas später. |
| **Beenden** | Rechtsklick auf das Symbol im Infobereich und **PuwBar beenden** wählen, um die Standard-Taskleiste zurückzubekommen. Erreichst du das Symbol nicht, drücke `Ctrl+Alt+Shift+X`. |
| **Wiederherstellung** | Stürzt PuwBar ab, kehrt die Standard-Taskleiste zurück und PuwBar startet selbst neu. Passiert es in der ersten Minute, bleibt es geschlossen. |
| **Deinstallieren** | Öffne **Installierte Apps** in den Windows-Einstellungen und entferne PuwBar. |

PuwBar läuft im Windows-Explorer, solange es aktiv ist. Es ersetzt keine Windows-Dateien.

## Erstellen

Erfordert Windows 11 (x64), Rust stable, MSVC Build Tools und Windows SDK `10.0.26100.0` oder neuer.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

Das Installationsprogramm landet unter `dist\puwbar-setup-v<version>-x64.exe`.

## Mitwirkende

Danke an alle, die geholfen haben, PuwBar zu verbessern.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Mitwirkende" />
</a>

## Unterstützen

Wenn dir PuwBar gefällt, kannst du mir einen Kaffee ausgeben: [paypal.me/erikpuw](https://paypal.me/erikpuw).

## Lizenz

[MIT](LICENSE)

<sub>Die Bilder sind Illustrationen mit Beispielsymbolen. Deine Apps behalten ihre eigenen Symbole.</sub>
