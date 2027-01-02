<p align="center">
  <img src="assets/puwbar.png" width="96" alt="Icône PuwBar">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Une barre des tâches en verre pour Windows 11.</b></p>

<p align="center">
  Transforme la barre des tâches Windows en verre flottant, avec Démarrer, Paramètres rapides et les menus assortis.<br>
  Gratuit et open source. L’installateur pèse moins de 1 Mo.
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <b>Français</b> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=Derni%C3%A8re" alt="Dernière version" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="Deux bureaux côte à côte, Liquid Glass à gauche et sans verre à droite : une page défile derrière la barre des tâches, puis les Paramètres rapides et le Calendrier s’ouvrent"></p>

<p align="center"><sub>La même barre des tâches en deux styles : <b>Liquid Glass</b> à gauche, sans verre (style <b>Windows 11</b>) à droite. Changez dans <b>Paramètres → Apparence</b>.</sub></p>

> **Téléchargez uniquement depuis la source de l’auteur.** PuwBar est publié uniquement sur [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar). Les copies venant d’autres sites peuvent avoir été modifiées.

[Installer](#installer) · [Verre](#verre) · [Sept styles](#sept-styles) · [Verre assorti](#verre-assorti) · [Zone de notification](#zone-de-notification) · [Widgets](#widgets) · [Bon à savoir](#bon-à-savoir) · [Compiler](#compiler)

## Installer

1. Téléchargez `puwbar-setup-v*-x64.exe` depuis la [dernière version](https://github.com/erikpuw/puwbar/releases/latest) et lancez-le.
2. Cliquez sur l’icône PuwBar dans la zone de notification pour ouvrir les **Paramètres**.

Nécessite Windows 11 (x64). Si vous utilisez un mod Windhawk qui modifie la barre des tâches, désactivez-le d’abord pour éviter les conflits.

## Verre

Le style par défaut, **Dépoli flottant**, floute tout ce qui passe derrière la barre des tâches. **Liquid Glass** courbe aussi l’arrière-plan sur les bords comme une lentille, illumine le bord près du curseur et crée une ondulation au clic. Les éléments plus larges paraissent plus épais et le reflet du bord varie selon le fond et le mouvement. Si vous désactivez les effets de transparence dans Windows, Liquid Glass devient une couleur unie.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="Gros plan sur la barre : une bande vert foncé s’adoucit sous le verre dépoli à gauche et se courbe sur le bord Liquid Glass à droite"></p>

Vous pouvez régler l’opacité sombre, le flou et la teinte (Système, Clair ou Sombre) séparément pour la barre des tâches et les menus.

## Sept styles

Choisissez un style dans **Paramètres → Apparence**. Il s’applique immédiatement.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Style Liquid Glass"><br><b>Liquid Glass</b><br>Les bords courbent l’arrière-plan et reprennent ses couleurs. Visible uniquement sur l’écran principal, et certains enregistreurs d’écran ne peuvent pas le capturer.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="Style Dépoli flottant"><br><b>Dépoli flottant (par défaut)</b><br>Flou léger avec ombre douce et brillance discrète.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="Style Cristallin"><br><b>Cristallin</b><br>L’arrière-plan reste net sous une bordure de verre.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="Style Dépoli plat"><br><b>Dépoli plat</b><br>Flou avec bordure fine et ombre légère.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="Style Reflet"><br><b>Reflet</b><br>Sans fond ni bordure. Les icônes se reflètent en dessous.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="Style Totalement transparent"><br><b>Totalement transparent</b><br>La barre native sans fond ni ligne de séparation.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Style Windows 11"><br><b>Windows 11</b><br>Sans verre. La couleur de Windows avec coins arrondis.</td>
</tr>
</table>

## Verre assorti

Les menus et panneaux peuvent aussi utiliser du verre dépoli. Activez ou désactivez chacun dans **Paramètres → Surfaces en verre**.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="Menu Démarrer en verre"><br><b>Menu Démarrer</b> et Recherche</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="Paramètres rapides en verre"><br><b>Paramètres rapides</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="Calendrier en verre"><br><b>Notifications</b> et <b>Calendrier</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="Liste de raccourcis en verre"><br><b>Listes de raccourcis</b>, menus contextuels, info-bulles et aperçus de fenêtres</td>
</tr>
</table>

## Zone de notification

Fusionnez la zone de notification avec la barre des tâches, séparez-la en groupes, ou faites les deux.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="En haut : applications et zone de notification fusionnées en une seule barre. En bas : la même barre séparée en groupes"></p>

<p align="center"><sub>En haut : fusionnée. En bas : fusionnée et séparée en groupes.</sub></p>

## Widgets

Surveillez le processeur, la mémoire, le réseau, la carte graphique et l’espace disque libre à côté de la barre des tâches. Cliquez sur CPU, RAM, réseau ou GPU pour voir ce qui les utilise ; PuwBar libère cette mémoire quand vous fermez le panneau.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="Widgets de la barre des tâches avec le panneau de détail CPU en Liquid Glass ouvert au-dessus"></p>

<p align="center"><sub>Anneaux circulaires compacts avec le panneau de détail CPU en Liquid Glass ouvert.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="Quatre styles de widgets compacts empilés : anneau circulaire, anneau carré, carré minimal et cercle minimal"></p>

<p align="center"><sub>De haut en bas : anneau circulaire, anneau carré, carré minimal et cercle minimal. Désactivez le Style compact dans <b>Paramètres → Widgets</b> pour revenir à la ligne de texte classique.</sub></p>

## Bon à savoir

| | |
|---|---|
| **Léger** | Utilise très peu de mémoire et presque pas de processeur au repos. |
| **Fonctions Windows** | Les icônes de la zone de notification, icônes masquées, menus contextuels, Démarrer et aperçus fonctionnent comme d’habitude. |
| **Position** | Suit les réglages de Windows, sur n’importe quel bord de l’écran, alignée à gauche ou centrée. |
| **Widgets** | Affiche l’usage du processeur, de la mémoire, du réseau, de la carte graphique et l’espace libre sur chaque lecteur, dans des bulles en verre à côté de la barre des tâches. Chacun a sa propre bulle. Cliquez sur CPU, RAM, réseau ou GPU pour voir les apps principales ou les débits en direct ; PuwBar libère cette mémoire à la fermeture. Désactivés par défaut. Activez chacun dans **Paramètres → Widgets**. Les bulles se masquent une par une s’il manque de place. Elles se masquent aussi quand la barre est à gauche ou à droite. |
| **Langues** | Vietnamien, anglais, chinois simplifié, japonais, coréen, thaï, espagnol, portugais, allemand, russe et français. À l’installation, l’application utilise la langue de Windows. Changez dans **Paramètres → Système**. |
| **Lancer avec Windows** | Demande les droits administrateur une fois pour démarrer dès la connexion. Si vous refusez, l’application démarre quand même, juste un peu plus tard. |
| **Quitter** | Faites un clic droit sur l’icône dans la zone de notification et choisissez **Quitter PuwBar** pour retrouver la barre standard. Si vous ne pouvez pas atteindre l’icône, appuyez sur `Ctrl+Alt+Shift+X`. |
| **Récupération** | Si PuwBar plante, la barre standard revient et PuwBar se relance seul. Si cela arrive pendant la première minute, il reste fermé. |
| **Désinstaller** | Ouvrez **Applications installées** dans les paramètres de Windows et supprimez PuwBar. |

PuwBar fonctionne dans l’Explorateur Windows tant qu’il est actif. Il ne remplace aucun fichier Windows.

## Compiler

Nécessite Windows 11 (x64), Rust stable, MSVC Build Tools et Windows SDK `10.0.26100.0` ou plus récent.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

L’installateur est créé dans `dist\puwbar-setup-v<version>-x64.exe`.

## Contributeurs

Merci à toutes les personnes qui ont aidé à améliorer PuwBar.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributeurs" />
</a>

## Soutien

Si PuwBar vous plaît, vous pouvez m’offrir un café : [paypal.me/erikpuw](https://paypal.me/erikpuw).

## Licence

[MIT](LICENSE)

<sub>Les images sont des illustrations avec des icônes d’exemple. Vos applications conservent leurs propres icônes.</sub>
