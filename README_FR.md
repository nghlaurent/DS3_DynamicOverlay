# Dark Souls III Overlay (hors ligne, lecture seule)

Un overlay Rust injecté dans un processus `DarkSoulsIII.exe` **déjà lancé**, en lecture seule. Il affiche un tableau de bord personnalisable : IGT, compteur de morts, NG+, boss, objets de progression et matériaux, ainsi que des panneaux de checks et de Real-bosses compatibles Randomizer.

![Dark Souls III Overlay](docs/overlay.png)

> **Hors ligne, lecture seule.** Aucun changement de flags ou de données de jeu par les trackers. Pas de contournement d’anti-triche.

> **Note de développement.** Adaptation de [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) de Sully et de ses contributeurs, réalisée avec l'aide d'un LLM et des essais en jeu de l'utilisateur.

> **Version du projet :** V1.0.0 — **App Ver. 1.15.2 / Regulation Ver. 1.35**. DS3 Static Item and Enemy Randomizer v0.4.1 testé sur des seeds randomisées.

> 🇬🇧 An English version of this document is available: [README.md](README.md).

---

## Sommaire

**Guide utilisateur**
- [Démarrage rapide](#démarrage-rapide)
- [Avertissements](#avertissements)
- [Installation](#installation)
- [Configuration (`ds3_overlay.toml`)](#configuration-ds3_overlaytoml)
- [Le tableau de bord : tuiles, modes de suivi et métriques](#le-tableau-de-bord--tuiles-modes-de-suivi-et-métriques)
- [Panneau des checks (compatible randomizer)](#panneau-des-checks-compatible-randomizer)
- [Panneau Real-bosses](#panneau-real-bosses)
- [Mode challenge](#mode-challenge)
- [Éditeur de layout](#éditeur-de-layout)
- [Dépannage](#dépannage)

**Référence technique**
- [Architecture](#architecture)
- [Format de layout (référence)](#format-de-layout-référence)
- [Métriques disponibles (référence)](#métriques-disponibles-référence)
- [Données du jeu (tables)](#données-du-jeu-tables)
- [Icônes](#icônes)
- [Développement](#développement)
- [Références](#références)
- [Licence](#licence)

---

# Guide utilisateur

## Démarrage rapide

Si un package Windows compilé est disponible dans l’onglet **Releases** de ce dépôt, téléchargez-le et extrayez-le. Sinon, récupérez les sources depuis GitHub et suivez [Compiler depuis les sources](#compiler-depuis-les-sources).

### 1. Lancez Dark Souls III hors ligne

Lancez le jeu hors ligne et laissez-le ouvert, de préférence avec un personnage chargé.

### 2. Lancez l'overlay

Dans le dossier de sortie du build, conservez ensemble les fichiers suivants :

| Fichier / dossier | Rôle |
|---|---|
| `ds3_overlay_injector.exe` | Lanceur |
| `ds3_overlay.dll` | Overlay DX11 |
| `ds3_overlay.toml` | Configuration |
| `layouts/` | Presets : `dashboard.toml` et `french_challenge.toml` |
| `tables/en/`, `tables/fr/` | Tables des boss, régions et checks par langue |
| `assets/icons/` | Icônes d'objets |
| `companion/ds3_checks_extractor.exe` | Extracteur du Randomizer DS3 |
| `companion/ds3_checks_extractor.pdb` | Symboles de debug de l'extracteur |
| `layout_editor.html` | Éditeur visuel autonome |
| `challenge_state.toml` | Statistiques challenge générées si nécessaire |

Lancez `ds3_overlay_injector.exe --dry-run` depuis un terminal, puis l'injecteur sans argument si la vérification réussit. L'overlay apparaît avec le HUD minimaliste en haut à droite par défaut. Réinjectez après chaque redémarrage du jeu, jamais deux fois dans le même processus.

**Raccourcis par défaut** (dans `ds3_overlay.toml`) :

| Touche | Action |
|---|---|
| F6 | Checklist : 17 emplacements d'objets clés majeurs |
| F7 | Liste des boss : 25 rencontres, région actuelle ou toutes les régions |
| F8 | Alterner les sections du HUD (Minimalist / Extended) |
| F9 | Masquer ou réafficher l'overlay |
| F10 | Real-bosses : identités réelles, sans localisation |

Les panneaux F6, F7, F10 et le layout Extended sont mutuellement exclusifs : ouvrir un panneau ferme les autres et sélectionne Minimalist.

### 3. Personnalisez votre tableau de bord

Ouvrez `layout_editor.html`. Les deux sections démarrent sur une grille 8×1 vide. Importez l’un des deux presets pour le modifier, ou créez votre propre tableau de bord, puis exportez `layout.toml`.

### 4. Ajustez l'apparence et le comportement

Modifiez `ds3_overlay.toml` à côté de la DLL. `anchor`, `offset_x`, `offset_y` règlent la position ; `icon_size` règle la taille des icônes. Les paramètres du style du layout ont priorité sur `scale` et `text_size`.

## Avertissements

- **Hors ligne uniquement** : aucune prise en charge du multijoueur.
- **Lecture seule des données du jeu** : aucun trainer, aucun réglage de la seed du jeu.
- Injection documentée (`LoadLibraryW` via `CreateRemoteThread`), sans contournement de protections.
- Sauvegardez vos parties et fermez complètement le jeu avant de remplacer la DLL.
- Les autres versions du jeu, mods et seeds arbitraires ne sont pas garantis.

## Installation

### Depuis une release GitHub (si disponible)

Configuration requise : Windows x64, Dark Souls III hors ligne, App Ver. 1.15.2 / Regulation Ver. 1.35. Téléchargez le package compilé depuis **Releases** si disponible, extrayez le dossier complet et suivez le [Démarrage rapide](#démarrage-rapide).

### Compiler depuis les sources

Clonez le dépôt ou téléchargez les sources via **Code → Download ZIP**. Une archive de sources ne contient pas de DLL précompilée. Installez Rust stable avec la toolchain Windows MSVC x64 (Rust 1.85+ est le minimum déclaré du workspace ; utilisez la version stable actuelle) et Visual Studio C++ Build Tools avec le SDK Windows.

#### Build standard

Depuis la racine du projet extrait, dans PowerShell :

```powershell
cargo build --release
```

Avec une cible native MSVC x64, les fichiers de sortie se trouvent dans `target/release/`. Une cible explicite `--target x86_64-pc-windows-msvc` utilise `target/x86_64-pc-windows-msvc/release/`.

#### Build développeur

```powershell
.\build.bat
```

La sortie est dans `dist/`. Ce build active les diagnostics supplémentaires F6/F7 (Pickup flag, Challenge, Ring Tracker, Item Tracker et Region diagnostic), y compris les exports de développement. Le build standard conserve les trackers normaux et la fenêtre de debug facultative, sans ces panneaux de développement.

Le build intègre le CSS, le JavaScript et le catalogue dans le HTML ; les sources de l'éditeur restent modulaires. Le registre d'objets est embarqué dans la DLL et n'est pas copié dans un dossier de sortie neuf. Aucun plugin ni dossier de plugins n'est généré. Les deux builds livrent l'EXE et le PDB du companion.

### Injecteur avancé (ligne de commande)

Ouvrez un terminal dans le dossier d'exécution :

```powershell
.\ds3_overlay_injector.exe --dry-run
.\ds3_overlay_injector.exe --dll ".\ds3_overlay.dll"
```

Injectez uniquement si la première commande réussit. Un chemin de DLL explicite peut être défini par `--dll "D:/DS3Overlay/ds3_overlay.dll"`. Aucun argument d'identifiant de processus n'est implémenté.

Avant une mise à jour, sauvegardez la configuration active, les layouts, les tables, les icônes et les statistiques challenge. Le build conserve les configurations, tables, layouts et assets existants ; le HTML généré et les binaires du companion sont actualisés. Si vous migrez depuis une ancienne checklist, remplacez les deux tables de checks localisées actives par les nouvelles versions de 17 lignes après sauvegarde. Les noms et niveaux de scaling de F7 proviennent aussi des tables actives. Sauvegardez avant `cargo clean`.

## Configuration (`ds3_overlay.toml`)

Modifiez le `ds3_overlay.toml` actif situé à côté de la DLL. Placez les clés racine avant les sections TOML telles que `[challenge]`. Les valeurs indiquées sont celles du **fichier distribué**, pas nécessairement les valeurs de repli du code si les clés sont absentes. Les exemples facultatifs sont commentés. La plupart des changements sont relus environ toutes les deux secondes ; les modifications invalides conservent la dernière configuration valide.

### Apparence & position

| Option | Type | Défaut distribué | Description |
|---|---|---|---|
| `overlay_visible` | bool | true | Visibilité du HUD au démarrage |
| `show_debug` | bool | false | Fenêtre de debug facultative |
| `keep_overlay_focus` | bool | true | Autoriser la capture des entrées pour interagir avec les panneaux |
| `anchor` | enum | "top-right" | top-left, top-right, bottom-left ou bottom-right |
| `offset_x`, `offset_y` | px | 16.0, 16.0 | Décalages en pixels depuis le coin |
| `scale`, `text_size` | number | 1.0, 18.0 | Valeurs de repli si le style du layout ne les définit pas |
| `icon_size` | px | 24.0 | Taille d'icône de référence |
| `gray_tint` | 0–1 | 0.40 | Teinte des objets non validés |
| `use_item_icons` | bool | true | Activer les icônes PNG |
| `icons_dir` | path | omis | Par défaut assets/icons ; redémarrer après modification |
| `layout_file` | path | "layouts/dashboard.toml" | Tableau de bord actif |
| `default_layout_section` | string | "minimalist" | Section initiale |

### Raccourcis clavier

| Option | Type | Défaut | Description |
|---|---|---|---|
| `layout_section_hotkey` | string | F8 | Parcourir les sections du HUD |
| `boss_panel_hotkey` | string | F7 | Afficher/masquer la liste des boss |
| `checks_panel_hotkey` | string | F6 | Afficher/masquer la checklist |
| `hide_all_hotkey` | string | F9 | Afficher/masquer tout l'overlay |
| `real_bosses_panel_hotkey` | string | F10 | Afficher/masquer Real-bosses |

### Panneaux boss, checks & Real-bosses

| Option | Type | Défaut | Description |
|---|---|---|---|
| `boss_panel_visible` | bool | false | F7 ouvert au démarrage |
| `boss_panel_scope` | enum | all-regions | Toutes les régions ou current-region |
| `boss_panel_expand_all_regions` | bool | false | Développer toutes les régions de F7 |
| `boss_panel_layout` | string | — | Géométrie x, y, largeur, hauteur |
| `boss_locale` | string | auto | Langue Steam du jeu, ou en/fr |
| `checks_panel_visible` | bool | false | F6 ouvert au démarrage |
| `checks_panel_scope` | enum | all-regions | Toutes les régions ou current-region |
| `checks_panel_expand_all_regions` | bool | false | Développer toutes les régions de F6 |
| `checks_panel_layout` | string | — | Géométrie indépendante de F6 |
| `real_boss_panel_visible` | bool | false | F10 ouvert au démarrage |
| `real_boss_panel_layout` | string | — | Géométrie indépendante de F10 |
| `data0_path` | path | — | Data0.bdt correspondant à la seed |
| `checks_extractor_path` | path | — | Chemin de l'extracteur DS3 |

Utilisez `current-region` pour limiter F6/F7 à la région détectée. L'ouverture d'un panneau sélectionne Minimalist. Au démarrage, si plusieurs options de visibilité sont vraies, F10 est prioritaire, puis F7, puis F6. Une chaîne vide désactive un raccourci. La langue s'applique aux tables et aux identités Real-bosses ; `auto` lit la langue Steam du jeu lorsqu'elle est disponible, avec repli sur le manifeste puis l'anglais. Forcez `en` ou `fr` si nécessaire. L'éditeur a son propre sélecteur de langue.

Placement facultatif des panneaux (pixels ou pourcentages, positions négatives depuis le bord opposé) :

```toml
# boss_panel_layout = "-5, 10, 25%, 92%"
# checks_panel_layout = "5, 10, 25%, 92%"
# real_boss_panel_layout = "-5, 10, 25%, 92%"
```

### Randomizer, logs et plugins

```toml
# data0_path = "C:/.../ModEngine2/mod/Data0.bdt"
# checks_extractor_path = "companion/ds3_checks_extractor.exe"
log_enabled = false
# log_level = "debug"

[plugins]
enabled = true
dir = "plugins"
disabled = []
```

Le chemin facultatif de l'extracteur pointe par défaut vers le companion (repli vers l'EXE adjacent). La journalisation s'applique à l'injection ; niveaux error, warn, info, debug, trace, et RUST_LOG prioritaire. Les plugins nécessitent un registre de confiance explicitement activé ; aucun plugin ni raccourci plugin n'est distribué. Redémarrez après modification des plugins ou assets.

### Bloc `[challenge]`

Voir [Mode challenge](#mode-challenge) pour les règles et les tuiles PB/TRIES.

## Le tableau de bord : tuiles, modes de suivi et métriques

Tout le HUD est piloté par le layout : les tuiles occupent une ou plusieurs cellules de la grille.

### Types de tuiles

| Type | Fonction |
|---|---|
| metric | Compteur, temps, progression de groupe, record |
| item | Inventaire, progression permanente, équipement ou geste |
| label | Titre ou texte statique personnalisé |

### Modes de suivi d'un objet

| Mode | Comportement |
|---|---|
| Quantité | Titanites et gemmes : quantité réelle en inventaire |
| Progression | Estus / os : possédés + utilisés |
| Possession et utilisation | Cendres, charbons, clés : état permanent si le flag est confirmé |
| Équipement | Anneaux de malus : surbrillance s'ils sont équipés |
| Geste | Voie du Dragon : possession du geste, pas collecte à un emplacement |

Objets suivis : 11 fragments d'Estus et 10 fragments d'os de mort-vivant (possédés + utilisés), 4 Cendres des Seigneurs (possédées/déposées), 4 charbons de forge (possédés/donnés), 14 objets de progression (11 avec flags d'utilisation confirmés), six matériaux de titanite, 16 matériaux d'infusion et neuf anneaux de malus. La Voie du Dragon est une tuile de geste séparée, pas un check de localisation. Les anneaux indiquent leur équipement actuel. Les icônes masquent les états textuels lorsqu'elles sont disponibles ; les quantités numériques restent visibles. Sans icône, l'état reste lisible. Le suivi permanent repose sur les flags vérifiés, sans double comptage. Tous les objets de progression ne disposent pas d'un flag d'utilisation permanent confirmé.

### Sections

Minimalist affiche les compteurs essentiels ; Extended ajoute les compteurs de boss détaillés et la progression des objets. Deux presets sont fournis dans [layouts/](layouts/) :

| Layout | Minimalist | Extended |
|---|---|---|
| [dashboard.toml](layouts/dashboard.toml) (par défaut) | 8×1 · 5 tuiles | 8×8 · 56 tuiles |
| [french_challenge.toml](layouts/french_challenge.toml) | 9×1 · 6 tuiles | 9×9 · 66 tuiles |

Pour utiliser le preset French Challenge, renseignez à la racine de `ds3_overlay.toml` :

```toml
layout_file = "layouts/french_challenge.toml"
```

Activez et configurez séparément `[challenge]` pour suivre les tentatives et records. Aucun preset ne se charge automatiquement dans l’éditeur.

## Panneau des checks (compatible randomizer)

### Utilisation de base

- **F7 Boss panel :** 25 rencontres (19 jeu de base, 6 DLC), regroupement régional, info-bulles de localisation et niveaux de scaling issus des tables. En Randomizer, ce panneau suit les arènes d'origine, non l'identité de remplacement.
- **F6 Checklist :** 17 emplacements correspondant aux objets clés majeurs de la liste d'indices du Randomizer v0.4.1. Le check représente un emplacement validé, pas nécessairement l'objet randomisé obtenu. La Clé de la tombe, les quatre charbons, le Four de transposition et la Voie du Dragon sont exclus par défaut ; le HUD peut toujours suivre ces objets.

### Vanilla (sans mods) : rien à faire

Laissez `data0_path` et `checks_extractor_path` commentés. F6 utilise les flags vanilla ; F10 liste les boss vanilla. F6/F10 affichent Vanilla Checklist / Vanilla Real-bosses.

### Avec le Randomizer (thefifthmatt)

Pour [DS3 Static Item and Enemy Randomizer](https://github.com/thefifthmatt/SoulsRandomizers/tree/master/DS3Randomizer) v0.4.1, indiquez le fichier de la seed exacte dans `data0_path`, et non le regulation.bin d'Elden Ring :

```toml
data0_path = "D:/DS3/Randomizer/Data0.bdt"
# checks_extractor_path = "companion/ds3_checks_extractor.exe"
```

F6 résout les flags d'acquisition disponibles dans Data0 ; F10 résout les identités depuis les dossiers `map/mapstudio/` et `event/` correspondants à côté de Data0. Aucun spoiler log n'est requis. Le jeu doit effectivement charger ces fichiers. En cas de changement de source, l'overlay recharge les données en arrière-plan sans réinjection ; cela ne change pas la seed du jeu en cours. Les correspondances inconnues ou invalides restent inconnues (`?`), sans deviner à partir des flags vanilla. F6/F10 affichent Randomizer Checklist / Randomizer Real-bosses si configurés, avec des informations d'indisponibilité si nécessaire. L'extracteur est exécuté comme un processus ordinaire : n'utilisez que des binaires de confiance.

La validation repose sur les flags de rencontre ; les futurs presets personnalisés ne sont pas garantis.

## Panneau Real-bosses

**F10 Real-bosses :** 25 noms de rencontre sans scaling en Vanilla ; 29 identités de boss/phases en Randomizer, sans localisation ni scaling. Quatre rencontres doubles partagent un flag de victoire : les deux entrées sont validées après la rencontre complète, non au changement de phase.

F10 est indépendant de F7 : la liste est alphabétique, sans indice de lieu. Configurez la visibilité initiale et le placement avec real_boss_panel_visible / real_boss_panel_layout. Les fichiers sources doivent appartenir à la seed active ; les identités non reconnues restent inconnues.

## Mode challenge

### Configuration (`[challenge]`)

Suivi facultatif du PB et des TRIES, désactivé par défaut. Dans la configuration :

```toml
[challenge]
enabled = true
budget_metric = "deaths"
budget_max = 0
start_flag = 0
```

| Option | Type | Défaut | Description |
|---|---|---|---|
| enabled | bool | false | Active le suivi |
| budget_metric | string | deaths | Métrique de budget |
| budget_max | entier | 0 | Limite de budget |
| start_flag | entier | 0 | Départ NG+0 automatique ; sinon transition observée |

### Métriques

| ID | Label | Signification |
|---|---|---|
| pb | PB | Record max ou min selon la tuile |
| nbtries | TRIES | Essais affichés à partir de 1 |

### Run deathless typique (budget_max = 0)

| Événement | PB | TRIES |
|---|---|---|
| Début d'une nouvelle run, aucun historique | 0 | 1 |
| 1 boss tué sans mort | 1 | 1 |
| Première mort | 1 (figé) | 2 |
| Autres morts de cette run | 1 | 2 |

### Activation en jeu

Ajoutez dans l'éditeur des tuiles PB (`pb`, avec `pb_metric = "bosses"`, `pb_mode = "max"`) et TRIES (`nbtries`) dans l'une des sections. TRIES démarre à 1. En mode max, le record conserve la plus haute valeur tant que le budget est respecté ; en mode min, la plus basse valeur à l'atteinte de l'objectif. Le suivi est suspendu lorsque l'état du jeu est inconnu ; NG+0 est pris en charge, pas les cycles ultérieurs. Un flag de départ non nul nécessite l'observation de sa transition. Le preset French Challenge fourni peut être sélectionné via layout_file. Les records sont conservés dans `challenge_state.toml` ; sauvegardez avant de les réinitialiser ou de modifier les règles.

## Éditeur de layout

![Éditeur de layout](docs/layout-editor.png)

Ouvrez `layout_editor.html` du dossier de sortie dans un navigateur (sans serveur). Dans le projet source, gardez `layout_editor_assets/` à côté. L’éditeur démarre avec deux grilles 8×1 vides (Minimalist et Extended, 0 tuile chacune). Utilisez **Importer** pour charger un preset fourni ou votre propre layout, ou partez de zéro. Déplacez/redimensionnez les tuiles, ajustez grille, couleurs, taille de police et labels, puis exportez le layout sous `layout.toml` (la section par défaut doit contenir au moins une tuile). Copiez-le dans layouts et renommez-le dashboard.toml, ou renseignez le nouveau chemin via layout_file dans ds3_overlay.toml. L'aperçu utilise des valeurs simulées, pas le jeu en direct. Les raccourcis du jeu se configurent directement dans ds3_overlay.toml. Sauvegardez vos fichiers. Les nouvelles icônes et polices nécessitent un redémarrage.

**Polices :** police globale dans [style].font, surcharge par tuile, recherche des polices système (Chromium compatible et autorisation), import de fichier .ttf/.otf/.ttc pour aperçu. Placez les polices externes dans fonts/ à côté de la DLL, indiquez le chemin dans le layout, puis redémarrez le jeu.

## Dépannage

| Problème | Vérification |
|---|---|
| L'injecteur ne trouve pas le jeu | Lancez DS3 hors ligne ; vérifiez avec --dry-run |
| DLL déjà chargée / processus protégé | Ne forcez pas l'injection ; fermez le jeu ou utilisez le mode hors ligne |
| LNK1104 sur un chemin de build long | Utilisez un chemin court ; cache isolé du companion dans target/companion-build |
| Absence d'icônes | Vérifiez assets/icons actif et les clés des tuiles ; redémarrez après ajout |
| Langue incorrecte | Forcez boss_locale en ou fr ; vérifiez les tables actives ; auto se replie sur l'anglais |
| Checks randomisés inconnus | Vérifiez Data0 correspondant et l'EXE companion ; les flags inconnus ne sont pas devinés |
| Real-bosses indisponibles | Vérifiez mapstudio et event de la même seed ; identités non reconnues restent inconnues |
| Challenge affiche --- | Activez le challenge, utilisez une run NG+0 prise en charge et vérifiez la sauvegarde |
| Modifications non appliquées | Modifiez la copie d'exécution, pas celle des sources ; attendez le rechargement ou redémarrez si nécessaire |

### Logs et diagnostics

Activez les logs avant réinjection si besoin. `logs/ds3_overlay.log` enregistre les diagnostics DLL, `logs/ds3_injector.log` ceux de l'injecteur et `logs/ds3_overlay_panic.log` peut contenir les détails de panic. Le journal de compilation de `build.bat` est `build.log`. Les exports développeur peuvent contenir des spoilers de seed : ne les partagez pas avec les participants d'un challenge à l'aveugle.

# Référence technique

## Architecture

| Projet | Rôle |
|---|---|
| crates/ds3_overlay_common | Config, layouts, types partagés, logs |
| crates/ds3_overlay_dll | Lecture de l'état DS3, trackers, HUD DX11 via hudhook |
| crates/ds3_overlay_injector | Injection x64 hors ligne via LoadLibraryW |
| companion/ds3_checks_extractor | Lecture Data0 des lots d'objets, maps et events |
| crates/ds3_overlay_plugin_api, sdk/ | Interfaces natives de plugins facultatifs |
| layout_editor_assets/, tools/ | Éditeur modulaire, générateur de catalogue, tests |

## Format de layout (référence)

Exemple de layout autonome (coordonnées à partir de zéro, sans chevauchement) :

```toml
default_section = "minimalist"
[grid]
columns = 8
unit_size = 48.0
gap = 2.0
border_radius = 6
window_padding = 8
[style]
scale = 1.0
text_size = 18.0
window_bg = [12, 12, 18, 166]
border_default = [100, 100, 110, 200]
border_complete = [60, 200, 90, 255]
tile_bg = [12, 12, 18, 180]
# font = "Consolas"
# font = "fonts/Custom.ttf"
label_scale = 0.65
value_scale = 1.15

[[section]]
name = "minimalist"
[[section.tile]]
kind = "metric"
metric = "bosses"
label = "BOSS"
show_max = true
col = 0
row = 0
[[section.tile]]
kind = "item"
key = "path_of_the_dragon"
col = 1
row = 0
```

Les couleurs de style utilisent des entiers RGBA (0–255). L'éditeur propose les autres options. Les clés des objets proviennent du registre, avec des entrées de geste et de boss également disponibles. `tables/goods.toml` des sources est embarqué ; une surcharge externe reste possible. Les flags et clés de région canoniques doivent correspondre entre les tables EN/FR.

**Champs de tuile :**

- Tous : col, row, w/col_span, h/row_span, show_border, font facultative.
- metric : metric, label, show_max, max (auto ou entier positif), icon facultatif ; pb_metric/pb_mode pour PB.
- item : key, icon facultatif. Le suivi DS3 dépend automatiquement du type d'objet ; les anciens champs historic/track_equipped n'activent pas une nouvelle politique.
- label : label, icon facultatif.
- Le format plat [[tile]] est aussi pris en charge ; il définit une section implicite default.

Les sections doivent avoir des noms distincts et non vides, les tuiles ne doivent pas se chevaucher et doivent rester dans leur grille. La police par tuile est définie par `font = "Arial"` ; champ absent ou vide = police du layout.

## Métriques disponibles (référence)

| ID | Signification |
|---|---|
| igt | Temps en jeu (HH:MM:SS) |
| deaths | Nombre de morts |
| ng_cycle | Cycle NG+ |
| bosses / bosses_base / bosses_dlc | Compteurs de rencontres (25 / 19 / 6) |
| estus_shards / bone_shards | Total possédés + utilisés (11 / 10) |
| cinders / coals / keys | Progression de groupe confirmée (4 / 4 / 11) |
| pb / nbtries | Record challenge / nombre d'essais affiché |
| status | État du jeu échantillonné |

Les clés d'objets peuvent aussi servir de métriques. Cette version ne comporte pas de métrique native de total de checks, de validation individuelle de phase, de version, personnage, Soul Level ou Souls. Les données localisées et le suivi permanent utilisent les offsets et flags déjà audités ; aucune nouvelle correspondance n'a été déduite lors de la promotion stable.

## Données du jeu (tables)

### Boss — `tables/<lang>/bosses.toml`

25 entrées par langue (19 jeu de base + 6 DLC). Chaque [[bosses]] définit name, region, flag et dlc ; region_name et place sont facultatifs. Les préfixes numériques du nom représentent le scaling du tableau fourni, pas un calcul dynamique. Les tables actives sont rechargées ; F10 vanilla supprime ces préfixes.

### Checks — `tables/<lang>/checks.toml`

| Champ | Description |
|---|---|
| region / region_name | Clé canonique de région / nom affiché optionnel |
| name / place | Nom et indication de lieu facultative |
| dlc | Marqueur DLC |
| dynamic | Résolution via Data0 si true |
| flag | Flag fixe pour un check statique |
| vanilla_flag | Flag d'acquisition en mode vanilla pour un lot |
| lot_id | Identifiant stable de ligne ItemLotParam |
| shop_flag | Flag de boutique validé |
| related_lot_ids / randomizer_lot_groups | Groupes de lots associés et variantes auditées |
| continuation_end | Borne de groupe contigu autorisé |
| unresolved | Check intentionnellement inconnu |

Le companion lit Data0 en arrière-plan ; les rapports temporaires sont supprimés après lecture. Aucun cache de flags permanent n'est distribué. Les flags dynamiques invalides ne se replient pas sur les flags vanilla.

### Régions — `tables/<lang>/regions.toml`

Correspondances map / PlayRegionID, pour classer les sous-régions. Conserver les clés canoniques entre EN et FR.

### Goods — `tables/goods.toml`

55 objets répartis dans [[groups]] / [[groups.items]] ; la Voie du Dragon est une entrée virtuelle supplémentaire. Le registre est embarqué dans la DLL et n'est pas copié dans un build neuf ; une surcharge externe reste possible.

| Champ | Description |
|---|---|
| kind / name du groupe | Type de suivi et nom du groupe |
| id | ID d'objet DS3 |
| key | Identifiant stable de tuile |
| name | Nom affiché |
| target | Maximum d'affichage facultatif |
| flag | Flag d'utilisation/dépôt/don vérifié, facultatif |
| storage | primary ou combined pour les IDs personnalisés |
| file | Nom PNG facultatif |

Les cendres, charbons et clés utilisent les flags confirmés et l'inventaire ; les autres groupes ont leur propre politique. Aucun nouveau flag ne doit être deviné.

## Icônes

Les PNG se trouvent dans `assets/icons/`, nommés d'après key ou file dans le registre. Une tuile peut surcharger son icône avec icon (sans extension). Gardez use_item_icons = true. Les 56 PNG fournis incluent la Voie du Dragon. Les icônes terminées restent visibles en couleur ; les autres sont assombries. Sans icône, l'état reste lisible. Redémarrez le jeu après ajout d'icônes. Les fichiers de jeu restent soumis à leurs droits propres.

## Développement

Régénérez le catalogue avec `python tools/gen_layout_catalog.py` après modification des tables ou icônes sources. Exécutez `python tools/check_release.py` (Python 3.11+ et Node) pour les vérifications statiques et de l'éditeur. Tests Rust sous Windows : `cargo test -p ds3_overlay_common -p ds3_overlay_dll -p ds3_overlay_injector`.

## Références

- [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) — projet d'origine / structure de la documentation
- [hudhook](https://github.com/veeenu/hudhook) — hook DirectX et ImGui
- [SoulsRandomizers](https://github.com/thefifthmatt/SoulsRandomizers/tree/master/DS3Randomizer) — DS3 Randomizer
- [Smithbox](https://github.com/vawser/Smithbox) — données et ressources DS3
- [Steamworks ISteamApps](https://partner.steamgames.com/doc/api/ISteamApps) — langue du jeu

## Licence

Basé sur [ER DynamicOverlay](https://github.com/Sully-/ER_DynamicOverlay) de Sully et de ses contributeurs. Adaptation DS3 utilisant [hudhook](https://github.com/veeenu/hudhook), ImGui et Rust. Code sous AGPL-3.0-only ; voir [LICENSE](LICENSE). Les icônes de jeu fournies par l'utilisateur pour les tests restent soumises à leurs propres droits ; ne distribuez les images que si vous y êtes autorisé. Ce projet n'est pas affilié à Dark Souls III.
