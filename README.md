# Fari

Fari est un langage de script dont la syntaxe s'inspire du vieux
français — les Serments de Strasbourg (842 apr. J.-C.), le plus ancien
texte proto-français conservé. Implémenté en Rust.

Un programme Fari se lance de deux façons :

- **interprété** (`fari prog.fari`) : le mode normal, avec tout le
  langage ;
- **compilé en exécutable natif** (`fari compiler prog.fari -o prog`) :
  un exécutable qui tourne sans Fari installé, pour un **sous-ensemble**
  du langage (le reste est refusé, avec la construction en cause). Avec le
  socle (la runtime incluse dans l'exécutable), pour Linux x86-64 et
  ARM64, Windows x86-64 et macOS (essayé sur un vrai Mac à puce Apple
  seulement). Sans runtime (niveau 4), seulement pour les programmes
  **entièrement typés** (`quet n: entier <- …`), sous Linux (x86-64,
  ARM64) et Windows x86-64 ; pas encore macOS.

Les tests et la CI comparent les programmes compilés à l'interpréteur
(sortie, erreurs, code de retour), sur Linux x86-64 et ARM64, un vrai
Windows et un vrai Mac. Ce qui se compile, ce qui est refusé et ce qui est
vérifié : [`COMPILATION.md`](COMPILATION.md).

```
quet nom <- "monde"
dist("Bonjour, " + nom + " !")

de i <- 1 jusques a 5:
    si i % 2 == 0:
        dist(i)
    ci fine
ci fine
```

## Fonctionnalités

- Langage complet : fonctions, classes/héritage, exceptions
  (`assaier`/`si damno`), compréhensions, slicing, modules (`querre`)
- ~400 fonctions natives : algorithmes, texte, maths, structures de
  données, E/S, réseau (TCP/UDP)
- **Texte** — interpolation et formats (`"{x:.2f}"`), textes sur
  plusieurs lignes (`"""…"""`) et bruts (`r"…"`), expressions régulières,
  Unicode (noms, catégories, graphèmes), ordre alphabétique de chaque
  langue, encodages (UTF-8, latin-1, Windows-1252, UTF-16), HTML, URL,
  Markdown — voir [`TEXTE.md`](TEXTE.md)
- **ActivityPub** — fédération sociale façon Mastodon
- **GUI** — boîtes de dialogue et fenêtres interactives (egui) pilotées
  depuis Fari
- **Agents IA** — appel simple à Claude, boucle d'outils agentique,
  agents persistants multi-agents
- **Fari-Navigator** — pilotage d'un navigateur Chromium réel (CDP), en
  pur Rust, sans Electron/Node
- **Shell** (`fari --shell`) — commandes Linux et code Fari sur la même
  ligne de commande : tuyaux, redirections, jokers, tâches de fond,
  complétion, historique ; `$ commande` et `$(commande)` dans les scripts
- **Écran plein** — fonctions `tui_*` : cadres, menus, champs de saisie,
  barres de progression, clavier et souris
- **Terminal graphique** (`fari --terminal`) — fenêtre à onglets, couleurs
  vraies, souris, sélection, copier-coller, zoom
- **Programmes autonomes** (`fari --empaqueter jeu.fari --avec images`) —
  un script, ses modules et ses fichiers deviennent un programme qui se
  lance sans Fari installé
- **Compilation native** (`fari compiler prog.fari -o prog`) — un
  exécutable sans interpréteur (voir plus haut), pour un sous-ensemble du langage
  (arithmétique, variables, conditions, boucles, fonctions, listes,
  dictionnaires et compréhensions, premières fonctions prédéfinies,
  méthodes de texte, types `entier` 64 bits), pour Linux x86-64 ou ARM64, Windows x86-64 et macOS
  (`--cible linux-aarch64`, `--cible windows-x86_64`, `--cible macos-aarch64`)
  — voir [`COMPILATION.md`](COMPILATION.md)
- **Jeux vidéo** — 2D, 3D, son, clavier, souris et manettes ; cinq façons
  d'écrire un jeu (boucle, rappels, objets et scènes, déclaratif, ECS) —
  voir [`JEUX.md`](JEUX.md)
- **Mathématiques** — entiers sans limite, fractions et racines exactes,
  complexes ; notation du tableau (`2x²`, `√2`, `½`, `n!`, `|x|`, `≤`) ;
  calcul formel (développer, factoriser, dériver, intégrer, limites) ;
  équations, inéquations, matrices, probabilités ; courbes zoomables et
  export PNG/SVG — voir [`MATHS.md`](MATHS.md)
- **Musique** — notes, accords, gammes et harmonie ; morceaux écrits en
  quelques lignes (`"do ré mi:2 | sol:4"`) ou par fonctions ; 128
  instruments et une batterie synthétisés, effets ; partitions gravées
  (fenêtre, PNG, SVG) ; MIDI, ABC, LilyPond, MusicXML, WAV, FLAC, OGG ;
  clavier de l'ordinateur en piano, clavier MIDI, micro (transcription,
  accordeur) — voir [`MUSIQUE.md`](MUSIQUE.md)
- **Science** — grandeurs avec leurs unités écrites dans le code
  (`30 km/h`, `v en m/s`, `20 °C`), vérifiées et converties ; mesures et
  incertitudes propagées (`9.81 ± 0.02 m/s²`), type A et B, écart
  normalisé ; constantes CODATA 2022 — voir [`SCIENCE.md`](SCIENCE.md)
- **Chimie** — 118 éléments et 3 558 noyaux ; formules et noms des
  espèces ; équations équilibrées, avancement, thermochimie ; pH de tout
  mélange, titrages, solubilité ; oxydoréduction et piles ; radioactivité
  — voir [`CHIMIE.md`](CHIMIE.md)
- **Physique** — mécanique, gravitation, fluides, électricité et
  résolution de circuits, optique, ondes et son, thermique, relativité,
  physique atomique, matériaux ; simulations de corps (ressorts, tiges,
  champs, chocs) animées dans une fenêtre — voir [`PHYSIQUE.md`](PHYSIQUE.md)
- **Biologie** — séquences d'ADN, d'ARN et de protéines (traduction, ORF,
  restriction, amorces, mutations), alignements (BLOSUM62), génétique
  (croisements, Hardy-Weinberg, khi-deux), populations, épidémies,
  enzymes — voir [`BIOLOGIE.md`](BIOLOGIE.md)
- **Médecine** — biostatistique (sensibilité et spécificité, rapports de
  vraisemblance, courbe ROC, accord de deux juges ou plus, concordance de
  Bland et Altman, corrélation intraclasse, alpha de Cronbach ;
  tests de McNemar, Fisher, Mann-Whitney, Wilcoxon, Kruskal-Wallis, analyse
  de variance, comparaisons deux à deux, corrélations, taille d'un effet ;
  survie de Kaplan-Meier, log-rank ; nombre de sujets et
  puissance ; synthèse d'études et biais de publication ; régressions à
  plusieurs facteurs (linéaire, logistique, de Poisson), modèle de Cox et sa
  vérification, risques concurrents ;
  figures : survie, courbe ROC, Bland et Altman, forêt, entonnoir),
  épidémiologie (prévalence, corrigée ou non, incidence, comparaison de
  risques et de taux, standardisation sur l'âge avec les populations types de
  l'OMS et de l'Europe, Mantel-Haenszel, mesures d'impact, table de mortalité,
  années de vie perdues), physiologie (pression moyenne, débit cardiaque,
  potentiel de membrane, IMC ; air alvéolaire, saturation et contenu du sang
  en oxygène, espace mort, shunt, compliance ; éjection du cœur, débit de
  Fick, résistance vasculaire, tension de paroi, écoulement de Poiseuille,
  onde de pouls ; clairance, filtration, réabsorption, échanges capillaires,
  pression osmotique, pH du sang ; influx nerveux, énergie ; force du muscle ;
  œil réduit), physique de l'imagerie (atténuation des rayons X,
  unités de Hounsfield, signal d'IRM, échos et Doppler des ultrasons ; aucune
  dose), génétique des familles (score LOD, distance génétique, déséquilibre
  de liaison, héritabilité ; ni risque d'une personne ou d'une famille, ni
  conseil génétique). Un outil de calcul et d'apprentissage, **pas un outil
  de soin**, qu'aucun spécialiste n'a relu — voir [`MEDECINE.md`](MEDECINE.md)
- **Astronomie** — positions du Soleil, de la Lune, des planètes, des
  comètes et de 2 896 étoiles ; levers et couchers, saisons, phases,
  éclipses, almanach, carte du ciel ; coordonnées ; astrophysique et
  cosmologie — voir [`ASTRONOMIE.md`](ASTRONOMIE.md)
- **Données d'expériences** — tableaux de mesures (unités, incertitudes,
  fichiers CSV), ajustements pondérés (incertitudes des paramètres, χ²),
  barres d'erreur, résidus et échelles log, statistiques de mesures,
  traitement de signaux — voir [`DONNEES.md`](DONNEES.md)
- **Capteurs** — cartes Arduino pilotées sans code pour la carte
  (Firmata), ports série, capteurs de l'ordinateur, carte et port simulés,
  acquisition avec courbe en direct — voir [`CAPTEURS.md`](CAPTEURS.md)
- **Tout en Rust** — hors bibliothèques du système (libc, affichage,
  pilotes graphiques), aucun code C : HTTPS (rustls + RustCrypto), bases
  SQL compatibles SQLite (Turso), archives zip, téléchargement de
  Chromium, son des jeux et micro (PulseAudio/PipeWire et ALSA parlés en
  Rust), export FLAC et OGG Vorbis

## Installation

### Sans compiler (Linux)

Chaque release contient Fari prêt à l'emploi pour Linux, sur processeur
Intel/AMD (`x86_64`) ou ARM (`aarch64`) :

```bash
curl -LO https://github.com/MrAdam19/Fari/releases/latest/download/fari-linux-x86_64.tar.gz
tar -xzf fari-linux-x86_64.tar.gz
mkdir -p ~/.local/bin && mv fari ~/.local/bin/
fari --version
```

Sur ARM, remplacez `x86_64` par `aarch64`. Il faut un Linux de 2022 ou plus
récent (glibc 2.35 : Debian 12, Ubuntu 22.04 et suivants). Si la commande
`fari` reste introuvable, ajoutez `~/.local/bin` au `PATH` ou ouvrez un
nouveau terminal. L'empreinte de chaque archive est jointe à la release
(`.sha256`), à vérifier avec `sha256sum -c`.

**Mettre à jour** : `fari --mettre-a-jour` télécharge la dernière version,
vérifie son empreinte, s'assure qu'elle se lance, puis remplace l'ancienne.
Fari ne contacte GitHub que lorsque l'on tape cette commande.

### Depuis le code

Nécessite [Rust](https://rustup.rs/) (édition 2021).

```bash
git clone https://github.com/MrAdam19/fari.git
cd fari
cargo build --release
```

Le binaire est produit dans `target/release/fari`. Pour mettre à jour :
`git pull`, puis `cargo build --release`.

## Utilisation

```bash
# REPL interactif
./target/release/fari

# Exécuter un script
./target/release/fari chemin/vers/script.fari

# Shell : commandes Linux et Fari mêlées
./target/release/fari --shell

# Terminal graphique (onglets ; aide : fari --terminal --help)
./target/release/fari --terminal

# Programme autonome : ./jeu se lance sans Fari installé
./target/release/fari --empaqueter jeu.fari --avec images --avec sons -o jeu

# Compilation native (sous-ensemble du langage) : ./calcul sans interpréteur
./target/release/fari compiler calcul.fari -o calcul
```

La première fois qu'un programme a besoin de la runtime, `fari compiler`
télécharge le socle de ce système depuis la release de la même version de
Fari, vérifie son empreinte, puis le garde. Sans runtime (niveau 4), il n'y
a rien à télécharger. Un programme compilé pour macOS n'est pas notarié par
Apple : reçu par téléchargement, il est bloqué par Gatekeeper (voir
[`COMPILATION.md`](COMPILATION.md#macos)).

Le programme empaqueté contient Fari, le script, les modules qu'il
charge (`querre`) et les fichiers ou dossiers donnés avec `--avec`, que
le script lit sous le même chemin qu'avant. Il marche sur le même système
(et le même processeur) que le `fari` qui l'a produit, ou sur celui de
`--cible` (`--cible linux-aarch64` : le `fari` de ce système est
téléchargé depuis la release de la même version ; `--base` en prend un
déjà là). Tous ses arguments vont au script (`arguments()`).

Dans le shell comme dans un script :

```
quet fichiers <- $(ls *.fari)
$ grep -c "savir" ${fichiers.split("\n")} | sort -t: -k2 -n
savir salut(nom): dist "Salut {nom}"
salut Adam | tr a-z A-Z
```

## Exemples

Le dossier [`exemples/`](exemples/) contient des programmes de
démonstration (tri, héritage/polymorphisme, blockchain, etc.) — voir
[`exemples/README.md`](exemples/README.md) — et
[`exemples/jeux/`](exemples/jeux/) huit petits jeux,
[`exemples/maths/`](exemples/maths/) des calculs et des courbes,
[`exemples/musique/`](exemples/musique/) de quoi composer, graver, jouer
et écouter, [`exemples/science/`](exemples/science/) des mesures et des
calculs de physique.

Un jeu en quelques lignes :

```
jeu_ouvrir("Mon jeu", 640, 360)
quet x <- 320
in quant jeu_image():
    si touche_enfoncee("gauche"): x <- x - 200 * jeu_dt()
    si touche_enfoncee("droite"): x <- x + 200 * jeu_dt()
    effacer("nuit")
    cercle(x, 180, 20, "or")
ci fine
```

Un peu de maths :

```
symboles x
dist resoudre(x² - 5x + 6 == 0)   # [2, 3]
dist deriver(x³·sin(x), x)        # x²(x·cos(x) + 3sin(x))
dist ½ + ⅓                        # 5/6
tracer(sin(x)/x, -20, 20)
```

## Tests

```bash
cargo test --release
```

## Documentation

- [`Fari.md`](Fari.md) — référence détaillée du langage et journal de
  développement
- [`TEXTE.md`](TEXTE.md) — texte : écriture, méthodes, formats, expressions
  régulières, Unicode, ordre alphabétique, encodages, HTML et URL
- [`CHIFFREMENT.md`](CHIFFREMENT.md) — chiffrement : clefs et mots de passe,
  garder des données chiffrées, relire celles de la 2.34.0 ou d'avant
- [`JEUX.md`](JEUX.md) — jeux vidéo : dessin, son, entrées, 3D, styles
- [`MATHS.md`](MATHS.md) — mathématiques : nombres exacts, notation, calcul
  formel, équations, matrices, probabilités, courbes
- [`MUSIQUE.md`](MUSIQUE.md) — musique : théorie, notation, composition,
  instruments et effets, partitions, fichiers, jeu en direct, micro
- [`SCIENCE.md`](SCIENCE.md) — science : grandeurs et unités, conversions,
  températures, mesures et incertitudes, constantes
- [`CHIMIE.md`](CHIMIE.md) — chimie : éléments, espèces et noms, réactions,
  thermochimie, acides et bases, oxydoréduction, cinétique, radioactivité
- [`PHYSIQUE.md`](PHYSIQUE.md) — physique : mécanique, circuits, optique,
  ondes, thermique, relativité, matériaux, simulations animées
- [`BIOLOGIE.md`](BIOLOGIE.md) — biologie : séquences, alignements,
  protéines, génétique, populations, épidémies, enzymes
- [`MEDECINE.md`](MEDECINE.md) — médecine : règles communes, puis cinq
  pages, [`BIOSTATISTIQUE.md`](BIOSTATISTIQUE.md),
  [`EPIDEMIOLOGIE.md`](EPIDEMIOLOGIE.md),
  [`PHYSIOLOGIE.md`](PHYSIOLOGIE.md),
  [`IMAGERIE.md`](IMAGERIE.md) et
  [`GENETIQUE.md`](GENETIQUE.md), avec formules, sources, unités et
  limites (calcul et apprentissage, pas de soin ; relu par aucun
  spécialiste)
- [`ASTRONOMIE.md`](ASTRONOMIE.md) — astronomie : dates, lieux,
  coordonnées, positions, levers et couchers, Lune, éclipses, carte du
  ciel, astrophysique
- [`DONNEES.md`](DONNEES.md) — données d'expériences : tableaux de
  mesures, fichiers CSV, ajustements, figures, statistiques, signaux
- [`CAPTEURS.md`](CAPTEURS.md) — capteurs : cartes Arduino, ports série,
  capteurs de l'ordinateur, acquisition, capteurs usuels
- [`NAVIGATOR.md`](NAVIGATOR.md) — documentation de Fari-Navigator
  (pilotage de navigateur)

## Licence

Fari est distribué sous licence [GPLv3](LICENSE).
