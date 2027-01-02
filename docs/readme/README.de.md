<div align="center">

<img src="../../public/logo.svg" width="96" height="96" alt="">

# RL Match Pulse

**Dein Rocket-League-Match auf dem zweiten Bildschirm: Spielstand, alle Ränge und dein MMR, live.**

<!-- languages -->
[English](../../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch**

[![Neueste Version](https://img.shields.io/github/v/release/crazyro6/rl-match-pulse?label=version&color=2f80ed)](https://github.com/crazyro6/rl-match-pulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/crazyro6/rl-match-pulse/total?color=2ea44f)](https://github.com/crazyro6/rl-match-pulse/releases)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](#installation)
[![MIT-Lizenz](https://img.shields.io/badge/Lizenz-MIT-lightgrey)](../../LICENSE)

[![Für Windows herunterladen](https://img.shields.io/badge/F%C3%BCr_Windows_herunterladen-2f80ed?style=for-the-badge)](https://github.com/crazyro6/rl-match-pulse/releases/latest/download/RL-Match-Pulse-setup.exe)

[Website und Demo](https://roypara.com/en/pulse/) · [Versionshinweise](https://github.com/crazyro6/rl-match-pulse/releases) · [Fehler melden](https://github.com/crazyro6/rl-match-pulse/issues/new/choose)

</div>

Kostenlose Windows-App. Die Oberfläche gibt es auf **Englisch und Spanisch**; die Menünamen unten sind
die der englischen Version.

![Ein 2v2-Match live](../../.github/capturas/partida.png)

## Was sie kann

**Match**
- Spielstand, Uhr und Ereignisse (Tore, Paraden, Demolierungen …) in Echtzeit.
- Rang, Division und MMR aller Spieler in 1v1, 2v2 und 3v3, mit Karrierewerten.
- Der Boost deines Teams. Den der Gegner sieht man nicht: Das Spiel sendet ihn nicht, während du
  spielst.
- Sitzungsübersicht: gewonnenes oder verlorenes MMR, Bilanz, Serie und Durchschnittswerte.

**Profil**
- Karrierewerte; Rang, MMR, Saisonspiele und Serie je Modus; Saisonbelohnungen, dein MMR-Verlauf und
  deine letzten Matches.
- Auch von jedem anderen Spieler: Suche den Namen oder klicke auf dessen Karte auf **Profile**. Häufig
  aufgerufene Spieler kannst du als Favoriten speichern.
- Die App erkennt anhand deiner Matches, wer du bist. Ändern kannst du das unter
  **Settings → Profile**.

**Verlauf**
- Alle Matches, nach Sitzungen gruppiert, mit Diagrammen zu MMR und Spielzeit.
- Eine Sitzung endet nach 2 Stunden Pause (einstellbar) oder mit **New**.
- **Settings → General** exportiert und importiert alles, für den Umzug auf einen anderen PC.

**Overlay**
- Deine Daten über dem Spiel: ein kleines und ein vollständiges Overlay, die bei jedem Tor erscheinen
  und beim Weiterspielen verschwinden. Jedes hat ein Tastenkürzel (**Alt + P** und **Alt + O**,
  änderbar).
- Du kannst sie dauerhaft anzeigen. Die App nennt dann die Kosten und fragt nach.
- Unter **Settings → Overlay** ziehst du die Elemente auf ein Bild des Spiels und legst Inhalt, Größe
  und Deckkraft fest.
- Standardmäßig aus. Das Spiel muss im randlosen Fenstermodus laufen.
- Solange etwas eingeblendet ist, läuft das Spiel etwas weniger flüssig. Ausgeblendet nicht.

**Im Hintergrund**
- Beim Schließen des Fensters bleibt die App neben der Uhr und zeichnet weiter auf. Beenden:
  Rechtsklick auf das Symbol, dann **Quit**.
- Sie meldet neue Versionen und aktualisiert sich mit **Update** selbst.

| Profil | Verlauf |
|---|---|
| ![Tab Profil](../../.github/capturas/perfil.png) | ![Tab Verlauf](../../.github/capturas/historial.png) |

## Installation

Du brauchst Windows 10 oder 11.

1. Installationsprogramm herunterladen und öffnen. Es ist nicht signiert, daher warnt Windows:
   **Weitere Informationen → Trotzdem ausführen**.
2. Bei geschlossenem Rocket League die Datei `TAGame\Config\DefaultStatsAPI.ini` im Installationsordner
   des Spiels öffnen und `PacketSendRate=0` in `PacketSendRate=30` ändern. Den Rest so lassen.
3. Spiel starten und einem Match beitreten. Die App verbindet sich selbst.

Ohne Spiel ausprobieren: **Settings → About → Demo mode**.

### Wenn etwas nicht klappt

| Problem | Lösung |
|---|---|
| Keine Verbindung oder ruckelnde Anzeige | Das Spiel hält eine eigene Kopie der Einstellungen in `Dokumente\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Prüfe bei geschlossenem Spiel, ob dort ebenfalls `PacketSendRate=30` steht und `Port` dem unter **Settings → Game connection** entspricht (49123). |
| Bei einem Spieler steht „No rank data“ | Prime findet ihn nicht. Auf der Switch ist das normal. |
| Die App hält dich für jemand anderen | Klicke auf deiner Karte auf **This is me**. |
| Dein MMR ist grau und zeigt „Pending“ | Das letzte Match zählt noch nicht: Das Spiel braucht etwa eine Minute. Casual-Matches ändern es nicht. |
| Das Spiel meldet eine doppelte Anmeldung | Du hast ein Prime-Token des Kontos eingetragen, mit dem du spielst. Nimm eines von einem Zweitkonto oder entferne es. |

## Ränge und Datenschutz

Das Match wird über die **Stats API** gelesen, die das Spiel selbst auf deinem PC bereitstellt. Die
Ränge kommen von [Prime](https://prime.rocketplanet.gg), über `roypara.com/api/rank`.

- Kein Konto und keine Einrichtung nötig.
- Die App sendet Namen und ID der Spieler im Match, auch deine, sowie der gesuchten Spieler. Der Server
  protokolliert nicht, wer abgefragt wird. Der Code liegt in [`server/`](../../server/README.md).
- Antwortet der Server nicht, werden die Ränge bei tracker.gg angefragt, das oft blockiert.
- Die App fragt außerdem bei GitHub nach neuen Versionen.
- Verlauf und Favoriten bleiben auf deinem PC.

**Mit eigenem Token (optional).** Unter **Settings → Ranks** eintragen. Es muss von einem
**Epic-Zweitkonto** stammen: Prime meldet sich damit im Spiel an und würde dich mit dem Hauptkonto aus
dem Match werfen.

## Mehr

Messwerte zur Leistung und Anleitung zum Bauen: [englisches README](../../README.md#performance).
Mitmachen: [CONTRIBUTING.md](../../CONTRIBUTING.md). Unterstütze das Projekt auf
[Ko-fi](https://ko-fi.com/roypara).

## Lizenz und rechtlicher Hinweis

Der Code steht unter der [MIT-Lizenz](../../LICENSE). Sie gilt nicht für die Rang-Symbole und
Spielbilder von Epic Games und nicht für den Ko-fi-Button.

Inoffizielle App, nicht mit Psyonix oder Epic Games verbunden.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
