<div align="center">

# Allium

**Client de chat de bureau léger pour un serveur local compatible OpenAI.**

<a href="README.md"><img src="https://img.shields.io/badge/lang-English-6e7681?style=for-the-badge" alt="English"></a>
<a href="README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-2f81f7?style=for-the-badge" alt="Français"></a>

[![Licence : MIT](https://img.shields.io/badge/Licence-MIT-green.svg)](LICENSE)
[![Plateforme](https://img.shields.io/badge/plateforme-Windows%2010%20%7C%2011-0078D4.svg)](#prérequis)
[![.NET](https://img.shields.io/badge/.NET-11-512BD4.svg)](https://dotnet.microsoft.com/)
[![React](https://img.shields.io/badge/React-19-61DAFB.svg)](https://react.dev/)
[![Version](https://img.shields.io/badge/version-1.0.0-orange.svg)](/Ziad-Yousfi/allium/releases)
[![Téléchargements](https://img.shields.io/github/downloads/Ziad-Yousfi/allium/total.svg)](/Ziad-Yousfi/allium/releases)

</div>

Allium est un client de bureau **non officiel** pour [Garlic LLM](https://github.com/leonardo-alegria/garlic-llm).
Il parle à un serveur local compatible OpenAI (Qwen3.5-9B, Ternary Bonsai 2.5 27B) et garde tout l'historique sur l'ordinateur.

Allium n'est pas un projet officiel de Garlic LLM.

## Pourquoi Allium

- **Léger** : environ 5 Mo pour l'application. WebView2 est déjà dans Windows 11.
- **Local** : les chats restent dans un fichier SQLite sur le disque. Pas de compte, pas de cloud.
- **Rapide** : la fenêtre met sa page en pause quand tu la réduis (166 Mo → 1,8 Mo).[[1]](#note-1)

## Stack

- **.NET 11 + WPF + WebView2** : la fenêtre.
- **React 19 + TypeScript + Vite** : l'interface.
- **SQLite** : l'historique local.

## Fonctions

- **Sidebar** : conversations groupées par date, recherche, nouveau chat, suppression. La flèche la réduit en un rail d'icônes, et Allium garde ce choix.
- **Chat** : historique persistant, réponse en direct, Markdown, bouton copier.
- **Modèle** : menu en haut à droite, propre à chaque chat. La liste vient du serveur.
- **Titre** : clic sur le titre pour le renommer.
- **Thèmes** : six couleurs (Émeraude, Océan, Violet, Ambre, Rose, Ardoise).
- **Paramètres** : thème, adresse du serveur, clé API, modèle par défaut.
- **Mémoire** : la fenêtre réduite met la page en pause.
- **Mises à jour** : un bouton dans **Paramètres** interroge GitHub. Si une version plus récente existe, il télécharge l'installateur et le lance.

## Prérequis

- Windows 10 1809 ou plus récent, ou Windows 11.
- WebView2. Windows 11 le contient déjà.
- Un serveur compatible OpenAI. L'adresse par défaut est `http://127.0.0.1:8080/v1`.

## Installation

1. Ouvre la [page des releases](/Ziad-Yousfi/allium/releases).
2. Télécharge `Allium-Setup-1.0.0.exe`.
3. Lance-le. L'installateur ne demande pas de droits administrateur et installe dans `%LOCALAPPDATA%\Programs\Allium`.
4. Ouvre **Paramètres** et saisis l'adresse du serveur et la clé API.

L'application est autonome : tu n'installes pas .NET.

## Lancement depuis le code

Double-clique sur `execute-bat.bat`. Au premier lancement, la compilation se fait seule.

Pour reconstruire après une modification du code : `build-app.bat`.

## Données

- Base SQLite : `%APPDATA%\Allium\allium_chats.db` (tables `chats` et `messages`).
- Réglages : `%APPDATA%\Allium\config.json` (thème et clé API).
- Au premier lancement, Allium reprend l'ancienne base et les anciens réglages s'ils existent.
- Pour repartir de zéro : fermer l'application et supprimer `%APPDATA%\Allium`.

## Clé API et dépôt Git

Aucune clé n'est écrite dans le code. Elle se saisit une fois dans **Paramètres** et reste dans `%APPDATA%\Allium\config.json`, hors du projet.

`.gitignore` exclut `config.json`, `.env` et les fichiers `*.db`. Le dépôt ne contient donc ni clé ni conversations.

Pour le chat terminal : la clé vient du même `config.json`, ou des variables `GARLIC_API_KEY` et `GARLIC_BASE_URL`.

## Développement

```bat
npm install
npm run build
dotnet publish desktop\Allium.csproj -c Release -r win-x64 --self-contained false -o desktop\publish
```

Aperçu de l'interface dans un navigateur (données de démonstration) : `npm run dev`.

Vérification du moteur sans ouvrir de fenêtre :

```bat
desktop\publish\Allium.exe --selftest
:: résultat : %APPDATA%\Allium\selftest.log
```

## Installateur

```bat
build-setup.bat
```

Résultat : `installer\output\Allium-Setup-1.0.0.exe` (environ 47 Mo).

- L'application est publiée en autonome : aucun .NET à installer chez la personne.
- Installation par utilisateur, sans droits administrateur, dans `%LOCALAPPDATA%\Programs\Allium`.
- Raccourci dans le menu Démarrer, raccourci bureau en option.
- Désinstallation par Windows, avec le choix de garder ou supprimer les conversations.

Il faut seulement WebView2, déjà présent sur Windows 11. Si Inno Setup n'est pas installé : `winget install JRSoftware.InnoSetup`.

Pour changer la version, modifie `MyAppVersion` dans `installer\Allium.iss`.

## Chat terminal

`allium_chat.py` reste disponible pour le chat en ligne de commande.

## Licence

MIT. Voir [LICENSE](LICENSE).

---

<a id="note-1"></a>[1] Mesuré avec le Gestionnaire des tâches sous Windows 11, fenêtre réduite, un chat ouvert.
