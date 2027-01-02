<div align="center">

<img src="../../public/logo.svg" width="96" height="96" alt="">

# RL Match Pulse

**Ton match de Rocket League sur l'autre écran : le score, le rang de chacun et ton MMR, en direct.**

<!-- languages -->
[English](../../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md)

[![Dernière version](https://img.shields.io/github/v/release/crazyro6/rl-match-pulse?label=version&color=2f80ed)](https://github.com/crazyro6/rl-match-pulse/releases/latest)
[![Téléchargements](https://img.shields.io/github/downloads/crazyro6/rl-match-pulse/total?label=t%C3%A9l%C3%A9chargements&color=2ea44f)](https://github.com/crazyro6/rl-match-pulse/releases)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](#installation)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-lightgrey)](../../LICENSE)

[![Télécharger pour Windows](https://img.shields.io/badge/T%C3%A9l%C3%A9charger_pour_Windows-2f80ed?style=for-the-badge)](https://github.com/crazyro6/rl-match-pulse/releases/latest/download/RL-Match-Pulse-setup.exe)

[Site et démo](https://roypara.com/en/pulse/) · [Notes de version](https://github.com/crazyro6/rl-match-pulse/releases) · [Signaler un bug](https://github.com/crazyro6/rl-match-pulse/issues/new/choose)

</div>

Application Windows gratuite. L'interface est en **anglais et en espagnol** ; les noms de menus
ci-dessous sont ceux de la version anglaise.

![Un match 2v2 en direct](../../.github/capturas/partida.png)

## Ce qu'elle fait

**Match**
- Score, chrono et événements (buts, arrêts, démolitions…) en direct.
- Rang, division et MMR de chaque joueur en 1v1, 2v2 et 3v3, avec les totaux de carrière.
- Le boost de ton équipe. Celui de l'adversaire n'est pas visible : le jeu ne l'envoie pas pendant que
  tu joues.
- Panneau de session : MMR gagné ou perdu, bilan, série et moyennes.

**Profil**
- Totaux et moyennes de carrière ; rang, MMR, matchs de la saison et série dans chaque mode ;
  récompenses de saison, ton MMR dans le temps et tes derniers matchs.
- Aussi celui de n'importe quel autre joueur : cherche-le par son nom ou clique sur **Profile** sur sa
  carte. Tu peux ajouter aux favoris ceux que tu consultes souvent.
- L'application détecte qui tu es à partir de tes matchs. Tu peux en choisir un autre dans
  **Settings → Profile**.

**Historique**
- Tous tes matchs, regroupés en sessions, avec des graphiques de MMR et de temps de jeu.
- Une session se termine après 2 heures sans jouer (réglable) ou avec **New**.
- **Settings → General** exporte et importe tout, pour changer de PC.

**Overlay**
- Tes données par-dessus le jeu : un petit overlay et un complet, qui s'affichent à chaque but et
  disparaissent à la reprise. Chacun a son raccourci (**Alt + P** et **Alt + O**, modifiables).
- Tu peux les laisser toujours affichés. L'application indique alors le coût et demande confirmation.
- Dans **Settings → Overlay**, tu places les éléments sur une capture du jeu et tu choisis leur contenu,
  leur taille et leur opacité.
- Désactivé par défaut. Le jeu doit être en mode fenêtré sans bordure.
- Tant que quelque chose est affiché par-dessus, le jeu est un peu moins fluide. Masqué, non.

**En arrière-plan**
- En fermant la fenêtre, l'application reste près de l'horloge et continue d'enregistrer tes matchs.
  Pour quitter : clic droit sur l'icône, puis **Quit**.
- Elle signale les nouvelles versions et se met à jour toute seule avec **Update**.

| Profil | Historique |
|---|---|
| ![Onglet Profil](../../.github/capturas/perfil.png) | ![Onglet Historique](../../.github/capturas/historial.png) |

## Installation

Il te faut Windows 10 ou 11.

1. Télécharge l'installateur et ouvre-le. Il n'est pas signé, Windows affichera donc un
   avertissement : **Informations complémentaires → Exécuter quand même**.
2. Rocket League fermé, modifie `TAGame\Config\DefaultStatsAPI.ini` dans le dossier d'installation du
   jeu : remplace `PacketSendRate=0` par `PacketSendRate=30`. Ne touche pas au reste.
3. Lance le jeu et rejoins un match. L'application se connecte toute seule.

Pour l'essayer sans le jeu : **Settings → About → Demo mode**.

### Si quelque chose ne marche pas

| Problème | Solution |
|---|---|
| Pas de connexion, ou un affichage saccadé | Le jeu garde sa propre copie des réglages dans `Documents\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Jeu fermé, vérifie qu'on y lit aussi `PacketSendRate=30` et que `Port` est celui de **Settings → Game connection** (49123). |
| Un joueur affiche « No rank data » | Prime ne le trouve pas. Sur Switch, c'est normal. |
| L'application te prend pour un autre | Clique sur **This is me** sur ta carte. |
| Ton MMR est grisé avec « Pending » | Il ne compte pas encore ton dernier match : le jeu met environ une minute à le mettre à jour. Les matchs occasionnels ne le changent pas. |
| Le jeu signale une double connexion | Tu as saisi un jeton Prime du compte avec lequel tu joues. Utilise celui d'un compte secondaire ou retire-le. |

## Rangs et vie privée

Le match est lu depuis la **Stats API**, les données fournies par le jeu sur ton PC. Les rangs viennent
de [Prime](https://prime.rocketplanet.gg), via `roypara.com/api/rank`.

- Aucun compte ni réglage nécessaire.
- L'application envoie le nom et l'identifiant des joueurs du match, toi compris, et de ceux que tu
  cherches. Le serveur ne garde pas trace des consultations. Son code est dans
  [`server/`](../../server/README.md).
- Si le serveur ne répond pas, les rangs sont demandés à tracker.gg, qui les bloque souvent.
- L'application demande aussi à GitHub s'il existe une nouvelle version.
- Ton historique et tes favoris restent sur ton PC.

**Avec ton propre jeton (facultatif).** Colle-le dans **Settings → Ranks**. Il doit venir d'un **compte
Epic secondaire** : Prime se connecte au jeu avec, et avec ton compte principal tu serais expulsé du
match.

## En savoir plus

Performances mesurées et compilation : [README en anglais](../../README.md#performance). Pour
contribuer : [CONTRIBUTING.md](../../CONTRIBUTING.md). Soutiens le projet sur
[Ko-fi](https://ko-fi.com/roypara).

## Licence et mentions légales

Le code est sous licence [MIT](../../LICENSE). Elle ne couvre ni les icônes de rang ni les images du
jeu, propriété d'Epic Games, ni le bouton Ko-fi.

Application non officielle, sans lien avec Psyonix ni Epic Games.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
