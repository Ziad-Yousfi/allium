# Allium 2 (Rust + egui)

Réécriture d'Allium sans .NET, sans WebView2 et sans npm. Tout est en Rust, et le but est d'occuper le moins de RAM possible.

## Lancer

- Tout prêt : `dist\Allium.exe` (un seul fichier, rien à installer).
- Recompiler : `build.bat` (demande Rust et les « Build Tools » C++ de Visual Studio).
- Installateur : `build-setup.bat` (demande Inno Setup).

L'historique et les réglages de la version .NET sont repris tels quels : mêmes fichiers dans `%APPDATA%\Allium`.

## D'où vient l'économie de mémoire

| Choix | Effet |
|---|---|
| egui avec un rendu CPU maison (`raster.rs`) au lieu d'OpenGL ou wgpu | pas de pilote graphique dans le processus |
| Image dessinée par bandes de 64 lignes, envoyée directement à la fenêtre | pas de copie de l'écran en mémoire, bandes inchangées ignorées |
| Polices de Windows projetées en mémoire | pages partagées avec le système, aucune police embarquée |
| Seuls les messages visibles sont mis en page | un long historique ne coûte que son texte |
| HTTP bloquant dans un thread court, TLS de Windows | pas de moteur asynchrone |
| Cache SQLite de 256 Ko | au lieu de 2 Mo |
| Fenêtre réduite | aucun dessin, pages inutiles rendues à Windows |

Au repos, l'application ne redessine rien.

## Code

| Fichier | Rôle |
|---|---|
| `src/main.rs` | fenêtre et boucle d'événements |
| `src/app.rs` | état, discussion, zone de saisie |
| `src/sidebar.rs`, `src/settings.rs` | barre latérale, paramètres |
| `src/markdown.rs` | affichage du Markdown |
| `src/raster.rs`, `src/platform.rs` | rendu CPU, appels Windows |
| `src/theme.rs`, `src/draw.rs` | couleurs, polices, icônes |
| `src/api.rs`, `src/net.rs` | API OpenAI, client HTTP |
| `src/db.rs`, `src/store.rs`, `src/updater.rs` | historique, réglages, mises à jour |
| `src/bin/allium_chat.rs` | chat terminal (remplace `allium_chat.py`) |

Tests : `cargo test`. Diagnostic : `Allium.exe --selftest`, résultat dans `%APPDATA%\Allium\selftest.log`.

## Limites connues

- Pas de prise en charge des lecteurs d'écran.
- Le proxy configuré dans Windows n'est pas utilisé.
- Les images des réponses s'affichent sous forme de lien.

## Licence

MIT.
