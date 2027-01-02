# Fari.md

## Contexte général

Fari est un langage de script interprété conçu par Adam, dont la syntaxe
s'inspire du vieux français (Serments de Strasbourg, 842 AD), le plus
ancien texte proto-français conservé.

**Réécriture complète et fonctionnelle en Rust** (l'ancienne version
Python `fari_ultime2.py` est dépassée — ne plus s'y référer).

Ce fichier est une **référence** (syntaxe, architecture, build) et le point
d'entrée recommandé pour reprendre le projet. L'historique détaillé de
chaque fonctionnalité/correction (avec dates, bugs trouvés, vérifications
effectuées) est dans [`CHANGELOG.md`](CHANGELOG.md).

### Emplacement & build
- Code : dépôt git `github.com/MrAdam19/Fari`, branche `master`
- Build : `cargo build --release` → binaire `target/release/fari`
- REPL : `cargo run`
- Fichier : `cargo run -- fichier.fari`
- Shell : `cargo run -- --shell` ; terminal graphique : `cargo run -- --terminal`
- Programme autonome : `fari --empaqueter script.fari -o programme [--avec dossier]`
- Tests : `cargo test --release`
- Releases : `.github/workflows/release.yml` compile Fari pour Linux
  (x86_64, aarch64, sur Ubuntu 22.04) et joint
  `fari-linux-<arch>.tar.gz` + `.sha256` à chaque release publiée
- Suite Fari : `./target/release/fari tests/fari/regression.fari`
  → doit afficher « ✓ TOUS LES TESTS PASSENT »
- Fuzzing (parser) : `fuzz/` (`cargo-fuzz`, cible `parser`, nécessite la
  toolchain nightly). `cargo +nightly fuzz run parser -- -max_total_time=60`
  — sur cette machine (peu de RAM, pas de swap), forcer un seul job de
  compilation (`CARGO_BUILD_JOBS=1`) pour éviter un OOM en compilant
  `headless_chrome`/`eframe` avec instrumentation ASAN. Crate exposée en
  bibliothèque (`src/lib.rs`) pour permettre au fuzz target d'appeler
  `fari::parse_only`.

### Consigne importante
Toujours viser la qualité et la complétude **maximales**, jamais une
version minimale. Rust idiomatique et performant. Ajouter des tests de
régression pour chaque fonctionnalité/correction (dans
`tests/fari/regression.fari` ET `tests/*.rs`).

### Architecture (src/)
- `lexer.rs` — source → jetons (jamais d'échec ni de panique)
- `expr.rs` — jetons → expressions (priorités, postfixes, interpolation)
- `parser.rs` — jetons → instructions et blocs (AST)
- `ast.rs` — types AST : Stmt, Expr, AssignTarget, BinOp, UnOp
- `interpreter.rs` — évaluation de l'AST, environnements
- `value.rs` — enum Value (Null, Bool, Int, Float, Str, List, Dict, Set,
  Queue, Stack, Instance, Func, Bytes, Cellule, Fil, et pour les maths
  Grand, Fraction, Complexe, Sym, Matrice, Intervalle)
- `error.rs` — FariError, Signal (Return/Break/Continue)
- `main.rs` — REPL, chargement de fichier, `--shell`, `--terminal`,
  `--mettre-a-jour`, `--empaqueter` ; un programme empaqueté exécute
  directement son script
- `typage.rs` — sous-ensemble typé, commun aux deux modes : types
  statiques des expressions, marquage des calculs entre `entier` typés
  (`Expr::EntierBin`/`EntierNeg`, 64 bits, dépassement = erreur), appelé
  par `parser::parse`
- `compilateur/` — `fari compiler` : `analyse.rs` (sous-ensemble,
  portées : refuse ce où la portée dynamique se verrait), `abaisser.rs`
  (AST → IR), `lieur.rs` (éditeur de liens ELF maison, x86-64 et ARM64 :
  code → socle), `lieur_pe.rs` (le même pour Windows, PE/COFF),
  `lieur_macho.rs` (le même pour macOS, Mach-O, avec signature ad hoc),
  `mod.rs` (commande, recherche du socle). Crates : `crates/fari-ir`
  (IR sans backend), `crates/fari-gen-cranelift` (IR → objet),
  `crates/fari-runtime` (runtime + binaire `fari-socle`, profil `socle`,
  cible musl), `crates/fari-abi` (contrat), `crates/fari-commun`
  (calculs sur des types simples partagés par l'interpréteur et la
  runtime : le tri, les bornes des tranches, les méthodes et découpages
  de textes, les encodages, les suggestions). Voir `COMPILATION.md`
- `paquet.rs` — programmes autonomes : copie de l'exécutable + script,
  modules (`querre`, cherchés dans les blocs imbriqués, rangés sous le
  chemin que calcule `paquet::chemin_depuis`, relatif au fichier qui
  importe) et fichiers (`--avec`) + fin de 24 octets (taille, signature) ;
  `querre` lit d'abord dans le paquet ; fichiers extraits au premier besoin dans
  `~/.cache/fari/paquets/<empreinte>/`, et `paquet::chemin` y renvoie les
  lectures (io, images, sons, 3D, musique, données, biologie) ;
  `--cible <système>` : base = `fari` de la release de la même version
  (cache `bases/<version>/<système>/`, empreinte vérifiée), `--base` : un
  `fari` donné ; système lu dans l'en-tête ELF/PE/Mach-O (`cible_de`)
- `mise_a_jour.rs` — `fari --mettre-a-jour` : dernière release GitHub,
  archive de la machine, empreinte SHA-256, essai du nouveau programme,
  remplacement par renommage ; refuse un programme de `cargo build`
- `shell/` — shell Fari : `syntaxe.rs` (analyse des commandes),
  `expansion.rs` (variables, `${…}`, jokers, accolades, tilde),
  `execution.rs` (tuyaux, redirections, groupes de processus, tâches),
  `commandes.rs` (commandes internes), `aiguillage.rs` (ligne Fari ou
  commande ?), `completion.rs` (complétion, coloration), `interactif.rs`
  (boucle interactive, invite, historique)
- `tui.rs` — écran plein `tui_*` (crossterm, double tampon)
- `terminal/` — terminal graphique (egui + `alacritty_terminal`) :
  `session.rs` (pseudo-terminal), `app.rs` (fenêtre, onglets, rendu),
  `clavier.rs` (séquences xterm), `dessin.rs` (cadres, blocs, braille),
  `theme.rs` (couleurs)
- `interruption.rs` — Ctrl-C (SIGINT) vérifié à chaque instruction
- `gui.rs` — boîtes de dialogue et fenêtre interactive (egui/eframe)
- `fenetres.rs` — boucle d'événements winit unique, pompée, partagée par
  `gui_*` et les jeux (winit n'en permet qu'une par processus ;
  `run_app_on_demand` n'est jamais utilisé ; `pomper_avec` pour une
  fenêtre sans eframe)
- `jeu/` — jeux vidéo (voir [`JEUX.md`](JEUX.md)) : `mod.rs` (état,
  `jeu_image`, dessin 2D, entrées, `jeu_lancer`), `fenetre.rs` (fenêtre :
  choix du rendu, eframe/wgpu pour la carte graphique),
  `fenetre_logicielle.rs` (rendu logiciel : winit + egui-winit +
  softbuffer), `raster.rs` (rastériseur des formes egui, fidèle à
  egui-wgpu, en bandes parallèles), `sans_fenetre.rs` (tests, captures),
  `dessin.rs` (commandes → formes egui), `couleur.rs`, `entrees.rs`,
  `images.rs` (images, animations, polices), `geometrie.rs` (collisions,
  vecteurs, bruit), `monde.rs` (objets, physique, scènes), `ecs.rs`,
  `son.rs` (décodage symphonia, mélangeur, synthèse), `son_pulse.rs`
  (protocole natif PulseAudio/PipeWire en Rust, crate `pulseaudio`),
  `son_alsa.rs` (ALSA directe par les ioctl du noyau, sans libasound ;
  Linux seulement, `son_alsa_absent.rs` ailleurs),
  `manettes.rs` (noms, états, manettes simulées), `manettes_linux.rs`
  (evdev `/dev/input`), `manettes_absentes.rs` (autres systèmes),
  `ui.rs` (boutons, cases, curseurs), `trois_d/` (`math.rs`,
  `maillage.rs`, `gpu.rs` WGSL, `logiciel.rs` rastériseur identique)
- `maths/` — mathématiques (voir [`MATHS.md`](MATHS.md)) : `mod.rs`
  (aiguillage des opérations et des fonctions, `intercepter` avant les
  fonctions natives), `nombre.rs` (entiers sans limite, fractions,
  complexes), `sym/` (calcul formel : `mod.rs` expressions simplifiées,
  `affichage.rs`, `poly.rs`, `calcul.rs` dérivées/limites/Taylor/sommes,
  `integrer.rs`, `resoudre.rs`), `matrice.rs` (coefficients exacts),
  `intervalle.rs` (inéquations, unions d'intervalles), `precision.rs`
  (chiffres exacts de π, e, √2…), `entiers.rs` (arithmétique),
  `fonctions.rs`, `analyse.rs`, `proba.rs`, `courbes.rs` (figures, PNG,
  SVG, fenêtre zoomable), `api*.rs` (fonctions Fari)
- `science/` — science (voir [`SCIENCE.md`](SCIENCE.md)) : `mod.rs`
  (`Value::Science`, opérateurs, table des fonctions, `intercepter` —
  appelé avant la musique et les maths, seulement pour ses propres noms ou
  quand un argument est une grandeur), `dimension.rs` (exposants des sept
  grandeurs de base, noms des grandeurs), `unite.rs` (table des unités,
  préfixes, lecture `km/h` / « kilomètre par heure », produits,
  conversions), `grandeur.rs` (valeur, unité, incertitude par composantes
  — corrélations exactes —, opérations, températures repérées, affichage),
  `constantes.rs` (CODATA 2022, UAI), `api.rs` (fonctions Fari). Dans le
  parser (`expr.rs`), une unité suit un nombre (`30 km/h` →
  `#grandeur(30, "km/h")`), `±` vaut `#mesure(a, b)` et `v en km/h`
  `#en(v, "km/h")`
- `musique/` — musique (voir [`MUSIQUE.md`](MUSIQUE.md)) : `mod.rs`
  (table des fonctions, `intercepter`, méthodes), `valeur.rs`
  (`Value::Musique` : note, intervalle, accord, gamme, morceau,
  instrument, instrument en direct ; opérateurs), `hauteur.rs`,
  `intervalle.rs`, `accord.rs`, `gamme.rs`, `harmonie.rs` (théorie),
  `reglages.rs` (diapason, tempéraments, notation anglaise),
  `notation.rs` (notation compacte, lecture et écriture), `morceau.rs`,
  `ecriture.rs`, `synthe/` (instruments : modèles physiques, FM, orgue,
  soustractif, batterie, échantillons et SoundFont ; effets ;
  `niveau.rs` : niveau automatique et plafond), `direct.rs`
  (instruments en direct, boucles), `volume.rs` (curseur des fenêtres), `audio.rs` (WAV, FLAC, OGG),
  `midi.rs`, `formats/` (ABC, LilyPond, MusicXML), `fichiers.rs`,
  `partition.rs` (gravure, fenêtre, PNG, SVG), `analyse.rs` (YIN,
  attaques, tempo, tonalité, transcription), `micro.rs` (capture,
  suivi, accordeur), `midi_entree.rs` (claviers MIDI), `clavier.rs`
  (piano au clavier de l'ordinateur), `api*.rs` (fonctions Fari)
- `ia.rs` — Agents IA (appel Claude, boucle d'outils, multi-agents)
- `activitypub/` — serveur fédéré (acteur, crypto, livraison, stockage)
- `web.rs` — client HTTP(S) commun (`ureq` 3 + `rustls`, cryptographie
  RustCrypto, racines Mozilla) : `http_get`/`http_post`/`telecharger`
  (texte, ou fichier tel quel avec un chemin)/`telecharger_octets`/`telecharger_json`,
  IA, ActivityPub, téléchargement de Chromium
- `bd.rs` — bases SQL (`ouvrir_bd`, `executer_sql`, `requete_sql`…) :
  moteur Turso, compatible SQLite (mêmes fichiers `.db`), une seule base
  partagée par fichier dans le processus
- `builtins/` — ~400 fonctions natives (algo, io, math, methods, net,
  system, chiffrement, text, navigator, mod)

### Chiffrement et mots de passe

> **⚠ Sécurité : de la 2.24.0 à la 2.34.0, Fari protège mal vos données et vos
> mots de passe. Mettez à jour.** Toutes les versions publiées avant la 2.35.0
> sont touchées. **La mise à jour ne répare pas ce qui a déjà été chiffré ou
> enregistré** : voyez [« Que faire »](#que-faire-après-la-mise-à-jour).

Les **octets** sont ce que rendent `lire_octets`, `octets` ou `chiffrer_aes`. Les
anciennes versions prenaient souvent le mot « Octets(12) », qui dit seulement
leur nombre, à la place de leur contenu.

| Défaut | Versions touchées | Dans la 2.35.0 |
|---|---|---|
| **`chiffrer_aes` et `dechiffrer_aes`** n'utilisent pas AES, mais un « ou exclusif » (XOR) : la clef se retrouve avec une partie du texte, et une modification passe inaperçue | 2.24.0 à 2.34.0 | corrigé : AES-256-GCM |
| **`hacher_mdp(mdp)`**, ou `cle_depuis_mdp(mdp)`, fait un seul SHA-256, trop rapide pour garder des mots de passe | 2.24.0 à 2.34.0 | corrigé : Argon2id |
| **`hacher_mdp(mdp, sel)`**, avec un sel choisi, a le même défaut | **toutes, 2.35.0 comprise** | gardé, pour ne pas casser d'anciens programmes : **à ne pas employer pour des mots de passe** |
| **Mot de passe en octets** : `verifier_mdp` accepte n'importe quel autre de même longueur | 2.24.0 à 2.34.0 | corrigé |
| **Sel en octets** : le même pour tous ceux de même longueur | 2.24.0 à 2.34.0 | refusé, par une erreur |
| **Empreintes `sha256` et `md5` d'octets** : la même pour deux fichiers différents de même taille | 2.24.0 à 2.34.0 | corrigé |
| **Signatures `hmac_signer`**, message ou clef en octets : la même pour deux messages, ou deux clefs, de même taille | 2.24.0 à 2.34.0 | corrigé |
| **Octets donnés à `chiffrer_aes`, `chiffrer_xor`, `base64_encoder` ou `http_post`** : contenu perdu | 2.24.0 à 2.34.0 | corrigé |
| **Octets écrits en JSON, CSV, YAML, dans une configuration ou l'environnement** : contenu perdu | 2.24.0 à 2.34.0 | refusé, par une erreur |
| **Octets écrits avec `ecrire`** : contenu perdu | 2.24.0 à 2.31.0 | corrigé depuis la 2.31.1 |
| **Octets enregistrés dans une base SQL** : contenu perdu | 2.24.0 à 2.27.0 | corrigé depuis la 2.27.2 |
| **Ensembles, `unique`, clefs de dictionnaire** : des octets différents de même taille sont confondus | 2.24.0 à 2.34.0 | corrigé |
| **Octets donnés aux fonctions de texte** | toutes, 2.35.0 comprise | [pas encore corrigé](#défauts-connus-pas-encore-corrigés) |

Avec un texte, `sha256`, `md5` et `hmac_signer` sont justes dans toutes les
versions.

#### Que faire après la mise à jour

1. **Mettez à jour tous les ordinateurs qui partagent les mêmes données** :
   `fari --mettre-a-jour`, à partir de la 2.30.2 ; avant,
   [réinstallez Fari](README.md#installation). `fari --version` doit donner
   2.35.0 ou plus. Les versions d'avant ne lisent ni les nouvelles données
   chiffrées, ni les nouvelles empreintes de mots de passe.
2. **Données chiffrées** : gardez les originaux et l'ancienne clef, relisez-les
   avec `dechiffrer_aes_ancien`, puis chiffrez-les de nouveau avec une clef
   neuve. Changez les mots de passe qu'elles contenaient : les copies déjà faites
   restent mal protégées. Certaines sont perdues, et une erreur le dit :
   [lesquelles, et comment faire](CHIFFREMENT.md#données-de-la-2340-ou-davant).
3. **Mots de passe** : employez `hacher_mdp(mdp)`, sans sel, et
   [remplacez chaque ancienne empreinte](CHIFFREMENT.md#remplacer-les-empreintes-de-la-2340-ou-davant)
   quand la personne se connecte. Une empreinte
   [faite d'octets](CHIFFREMENT.md#empreintes-faites-doctets) n'accepte plus
   rien : il faut un nouveau mot de passe.
4. **Empreintes et signatures de fichiers** : celles faites d'octets ne prouvent
   rien. Refaites-les à partir des fichiers d'origine.
   `sha256(lire_octets("photo.jpg"))` donne maintenant la même valeur que la
   commande `sha256sum photo.jpg`.
5. **Octets dans du JSON ou un texte** : passez par `base64_encoder`, puis par
   `base64_vers_octets` pour les relire.

Les fonctions, leurs limites et le format des données sont dans
[`CHIFFREMENT.md`](CHIFFREMENT.md). Aucun spécialiste de la sécurité n'a relu
ce module.

### Syntaxe (résumé)
- Déclaration : `quet x <- 42` (aussi `que` / `soit`) ; augmentée :
  `x +<- 1`, `lst[i] *<- 2`
- Affichage : `dist("txt")` ou `dist x`
- Condition : `si cond: … / altresi si … / altresi: … / ci fine` ;
  inline : `si cond: body`
- Boucles : `in quant cond: …` / `de i <- 1 jusques a 10: …` /
  `por cadhuna v in liste: …` (+ destructuration :
  `por cadhuna clef, val in dict:`) — fin par `ci fine`. `de i: entier <- 1
  jusques a 10:` fait de `i` un entier typé (voir plus bas)
- Fonction : `savir nom(a, b=defaut): … ci fine` ; lambda :
  `savir(x): expr`. Une fonction garde une copie des variables telles
  qu'elles étaient à sa définition : un nombre ou un texte global modifié
  ensuite y garde l'ancienne valeur (listes et dicts sont partagés) ;
  `partout x` dans la fonction lit et modifie la variable globale actuelle
- Classe : `archet Nom: … ci fine` ; instance : `x <- nouveau Nom(args)`
  ; héritage : `heriter("Enfant", "Parent")` ; self : `soi`
- Méthodes spéciales : `__init__`, `__ajouter__` … `__ge__`, `__texte__`,
  `__longueur__`, `__appel__`, `__iter__`
- Try/Catch : `assaier: / si damno e: / finalement: / ci fine`
- Booléens : `vrai`, `faux`, `nul` ; logique : `et`, `ou`, `non` ;
  `in` / `non in`
- Retour : `returnar` / `rendre` ; break/continue : `cessar` / `avant` ;
  lever : `lever "msg"`
- Ternaire : `val si cond autrement autre`
- Switch : `selon expr: cas v1: … / cas v1,v2: … / autrement: … / ci fine`
- Compréhensions : `[x*2 por cadhuna x in lst si x>0]`,
  `{k: v por cadhuna …}`
- Slicing (base-1, fin inclusive) : `lst[2..5]`, `lst[..3]`, `lst[4..]`,
  `lst[1..7 pas 2]`
- Affectation de tranche : `lst[a..b] <- iterable` (pas==1 splice, pas≠1
  1-à-1) — marche aussi sur le texte
- Import : `querre "fichier"` (plat : copie tous les noms du module) ;
  **espace de noms** `querre "fichier" comme M` → `M.fonction(...)` /
  `M.variable` / `M.variable <- v` (le module lui-même, partagé) ;
  **sélectif** `querre a, b de "fichier"` (copie ces noms). Le module est
  cherché **à côté du fichier qui l'importe** (en mode interactif : dossier
  courant), **exécuté une seule fois** (les imports suivants rendent le même
  module), dans son propre environnement (il ne voit pas les variables de
  celui qui l'importe) ; un **import circulaire** est une erreur
  (« 'querre': import circulaire (a.fari → b.fari → a.fari). »). Une
  fonction de module voit les noms de son module, même définis après elle,
  quel que soit le fichier qui l'appelle (récursion mutuelle OK) ; comme
  toute fonction, elle reçoit une copie des variables visibles à sa
  définition. Une erreur dans le code d'un module cite son fichier.
  Classes restent globales
- Index base-1 pour positif (`lst[1]`=premier), négatif standard
  (`lst[-1]`=dernier)
- Listes et dicts partagés par référence ; une liste qui se contient
  s'affiche `[1, [...]]`, deux structures circulaires distinctes ne se
  comparent pas (« Comparaison impossible : structure circulaire ») ;
  `trier` sur des éléments incomparables : l'erreur de `<` (tri par fusion
  stable de `crates/fari-commun`) ; annotation `liste` / `dict` sans type
  d'éléments, ou listes et dictionnaires typés (ci-dessous) ; les autres
  types paramétrés (`liste[nombre]`, `dict[entier, texte]`) : pas pris en
  charge
- `ci fine` obligatoire pour tout bloc multi-lignes (sauf inline
  `si cond: body`) : un bloc que la fin du fichier atteint avant son
  `ci fine` est une erreur de syntaxe
- Types optionnels sur paramètres : `savir carre(x: entier): x * x`
  (opt-in, vérifié à l'appel, valeur par défaut comprise)
- Sous-ensemble typé : `quet n: entier <- 0` (vérifié à chaque
  affectation ; aussi `reel`, `bool`, `texte`), `savir f(n: entier) rend
  entier:` (résultat vérifié) ; un calcul entre `entier` typés tient sur
  64 bits, sinon erreur « Dépassement »
- Variable de boucle typée : `de i: entier <- a jusques a b pas p:` (seule
  annotation permise). `i` est vérifiée à chaque affectation, ses calculs
  tiennent sur 64 bits (`i + 1` au plus grand entier : « Dépassement » ;
  la boucle, elle, s'y termine normalement) ; `i <- i + 10` ne change que
  le tour en cours. Les bornes et le pas doivent être des entiers, sans
  conversion : « Début du 'de' — type 'entier' attendu, reçu 'reel'
  (valeur : 1.9). ». Après la boucle, `i` n'existe plus et un `i` de
  dehors a gardé sa valeur. Sans annotation, rien ne change (bornes
  converties en entiers, calculs sans limite)
- Listes typées : `liste[entier]`, `liste[reel]`, `liste[bool]`,
  `liste[texte]` (variable, paramètre, valeur par défaut, `rend`). **Une
  nouvelle liste naît typée ; une liste qui existe déjà ne change jamais de
  type.** À un endroit annoté, ce qui crée une liste la crée typée :
  littéral, `[]`, compréhension, `+`, `*`, tranche, `copier()`,
  `sous_liste()`, et les prédéfinies qui rendent une liste neuve
  (`intervalle`, `trier`, `mots`, `diviser`, `clefs()`…) ; chaque élément est
  vérifié, sans conversion (`2` n'entre pas dans une `liste[reel]`, un
  entier au-delà de 64 bits pas dans une `liste[entier]`) : « Variable 'm' :
  élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a). ». Une liste
  sans type qui existe déjà est refusée (« type 'liste[entier]' attendu,
  reçu 'liste' ») : `a.copier()` ou `copie_profonde(a)` en fait une copie
  typée. Le type vit sur la liste : tout ajout est vérifié, par n'importe
  quel nom (`ajouter`, `inserer`, `etendre`, `l[i] <-`, affectation de
  tranche) ; un ajout
  refusé laisse la liste intacte (rien n'est vérifié au retrait). Hors
  annotation, `+`, `*`, tranche, `copier()`, `sous_liste()` d'une
  `liste[T]` donnent une `liste[T]` ; liste typée + liste sans type (dans
  les deux ordres) : une `liste[T]`, les éléments de l'autre vérifiés —
  ainsi, après `quet total <- []` puis `total <- total + l` (`l` une
  `liste[entier]`), `total` est une `liste[entier]` et `total.ajouter("x")`
  est refusé ; `liste[entier] + liste[texte]` : « Opération '+' invalide
  entre liste[entier] et liste[texte] ». Une variable `liste[T]` garde son
  type (`l <- 5` refusé) ; une variable `liste` accepte toute liste.
  Affichage, `=`, `!=`, `in` et `type(l)` (« liste ») ne voient pas le type.
  L'erreur d'un élément vient après le calcul de toute l'expression, et
  les éléments sont numérotés dans la liste finale : `quet l: liste[entier]
  <- [1] + [2.5]` donne « élément 2 » ; `l +<- [8, "z"]` donne
  « Opération '+' : élément de liste[entier] — … ». Un programme qui
  attrape l'erreur avec `assaier` voit donc les effets de bord de
  l'expression (un appel de fonction dans `[1, "a"] + f()` a eu lieu)
- Listes typées imbriquées : `liste[liste[entier]]`,
  `liste[liste[liste[texte]]]`… (63 niveaux au plus ; `liste[liste]` est
  refusé : écrire le type des éléments). Chaque liste vérifie son niveau :
  les lignes d'une `liste[liste[entier]]` sont des `liste[entier]`, et une
  ligne tirée de la matrice reste typée. Les listes que l'expression crée,
  à chaque niveau, naissent du type de leur place : aux endroits annotés,
  et quand elles entrent dans une liste typée (`m.ajouter([1, 2])`,
  `m.inserer(i, …)`, `m.etendre(…)`, `m[i] <- [1, 2]`, affectation de
  tranche, `m + [[3]]`), même si `m` est arrivée par un paramètre `liste`.
  Une liste qui existe déjà sans type est refusée, même dans un littéral
  neuf (`[u, [1]]`), et n'est jamais modifiée ; une modification refusée
  ne change rien, à aucun niveau. Le message donne le chemin : « Variable
  'm' : élément 2, élément 1 — type 'entier' attendu, reçu 'reel' (valeur :
  2.5). », « ajouter(): élément de liste[liste[entier]] — type
  'liste[entier]' attendu, reçu 'liste' (valeur : [1]). ». **Le littéral
  répété partage ses lignes, `copie_profonde` les sépare** :
  `m <- [[0] * 2] * 2` puis `m[1][1] <- 5` donne `[[5, 0], [5, 0]]` ;
  `c <- copie_profonde([[0] * 2] * 2)` puis `c[1][1] <- 5` donne
  `[[5, 0], [0, 0]]` (typée ou non, l'original intact) ; `+`, tranche,
  `copier()` et `*` font une nouvelle liste extérieure aux mêmes lignes.
  **Pour convertir une liste sans type** :
  `quet t: liste[liste[entier]] <- copie_profonde(u)` crée des listes
  typées à tous les niveaux, chaque élément vérifié, sans toucher à `u`
  (`u + []` et `u.copier()` gardent les lignes de `u`, sans type : refus).
  De même, `trier` et `inverser` créent la liste extérieure mais gardent
  les lignes de leur argument, sans type pour un littéral ou une liste
  sans type : `quet t: liste[liste[entier]] <- trier([[2], [1]])` est
  refusé, **`copie_profonde(trier([[2], [1]]))` est la façon de faire**.
  Une matrice déjà typée se trie directement : `trier(m)` garde ses
  lignes typées (partagées avec `m`).
  Une liste typée ne se contient pas (`m.ajouter(m)` est refusé par le
  type) ; une liste sans type peut se contenir, et contenir une liste
  typée. Compilé : avec le socle, et sans runtime (niveau 4) avec les
  mêmes règles et les mêmes messages (voir [`COMPILATION.md`](COMPILATION.md))
- Dictionnaires typés : `dict[texte, V]`, V = `entier`, `reel`, `bool`,
  `texte` ou une liste typée (`dict[texte, liste[entier]]`…) ; les clés
  sont des textes. Mêmes règles que les listes typées : **un nouveau
  dictionnaire naît typé, un dictionnaire qui existe déjà ne change jamais
  de type.** À un endroit annoté (variable, paramètre, valeur par défaut,
  `rend`) naissent typés : `{…}`, `{}`, une compréhension, `d.copier()`,
  `copie_profonde(d)`, `dict()`, `frequences(l)`, `zip_dict(…)`,
  `pivoter_dict(d)`. Un dictionnaire sans type qui existe déjà est refusé
  (« type 'dict[texte, entier]' attendu, reçu 'dict' ») et n'est jamais
  modifié : `u.copier()` en fait une copie typée, chaque valeur vérifiée ;
  si ses valeurs sont des listes sans type, il faut `copie_profonde(u)`.
  Le type vit sur le dictionnaire : tout ajout est vérifié, par n'importe
  quel nom (`d[k] <- v`, `d[k] +<- v`, `definir`, `mettre_a_jour`, et les
  prédéfinies qui écrivent dans un dictionnaire : `config_definir`,
  `graphe_ajouter_arete`, `composant_ajouter`…), sans conversion ; un ajout
  refusé ne change rien (`mettre_a_jour` : aucune des paires). Une clé qui
  n'est pas un texte est refusée à l'écriture ; les lectures (`d[1]`,
  `in`, `obtenir`) et les retraits la convertissent comme avant. Les
  listes qu'une expression crée naissent typées en entrant dans un
  `dict[texte, liste[T]]` (`d[k] <- [1]`, `d[k] +<- [2]`,
  `d.definir(k, [1])`, `d.mettre_a_jour({k: [1]})`) ; une liste sans type
  qui existe déjà est refusée. Messages : « Variable 'algos' : clé 'tri
  rapide', élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a). »,
  « Clé 'b' : valeur de dict[texte, reel] — type 'reel' attendu, reçu
  'entier' (valeur : 2). », « Clé de dict[texte, reel] — type 'texte'
  attendu, reçu 'entier' (valeur : 1). ». `obtenir(k, défaut)` ne vérifie
  pas le défaut (il n'est pas rangé). L'ordre des clés, le partage et la
  clé absente ne changent pas. Pas de dictionnaire typé dans un autre
  dictionnaire ou une liste typés. Un `dict` sans type accepte toujours
  tout. Compilé : avec le socle, et sans runtime (niveau 4) avec les
  mêmes règles et les mêmes messages (voir [`COMPILATION.md`](COMPILATION.md))
- Concurrence : `partage(v)` (cellule thread-safe), `fil(fonction, …)`
  (vrai thread OS), `attendre_fil(f)` / `attendre_fils([f…])`
- Commandes : `$ ls -la | grep x` (instruction ; suite sur plusieurs lignes
  si elle est inachevée) ; `$(commande)` (expression : texte sans fins de
  ligne finales) ; `$x` = variable Fari puis d'environnement, `${expr}` =
  expression Fari, une liste donne un argument par élément ;
  `sh(cmd)` → statut, `sh_sortie`, `sh_lignes`, `sh_statut()`
- Agents IA (clé dans `ANTHROPIC_API_KEY`) : `ia_demander(prompt, options)`,
  `ia_agent(prompt, outils, options)`, `ia_creer_agent(systeme, outils,
  options)` + `ia_envoyer(agent, message)` ; `options` = dict `{modele,
  systeme, max_jetons, reflexion, effort, max_iterations}`. `effort` :
  `bas`, `moyen`, `haut`, `tres_haut` ou `max` (ou `low` … `max`), envoyé
  comme `output_config.effort` ; absent → `high` sur Claude Opus 5.6
  (`claude-opus-5-6`, modèle par défaut), défaut du modèle sinon.
  Claude Opus 5.6 réfléchit toujours : `reflexion` n'y change rien, c'est
  `effort` qui règle la profondeur. La réflexion compte dans `max_jetons`
  (16000 par défaut). Une réponse coupée par cette limite est une erreur,
  même s'il y a déjà un début de texte : augmenter `max_jetons` (pour un
  agent persistant, dans les options de `ia_creer_agent`) ou baisser
  `effort`. Un agent persistant reste utilisable : la réponse coupée
  n'entre pas dans son historique. Un appel de plus de 10 minutes est
  aussi une erreur
- Écran plein : `tui_ouvrir()`, `tui_ecrire(x, y, texte, style)`,
  `tui_cadre`, `tui_barre`, `tui_menu`, `tui_saisie`, `tui_touche`,
  `tui_rafraichir()`, `tui_fermer()` (coordonnées base 1)
- Jeux : `jeu_ouvrir(titre, l, h)` puis `in quant jeu_image(): …` (ou
  `jeu_lancer`, objets/scènes, monde déclaratif, ECS) ; dessin
  `effacer`, `rectangle`, `cercle`, `dessiner_texte`, `dessiner_image`… ;
  entrées `touche_enfoncee`, `souris_appuyee`, `manette_stick`… ; son
  `son_synthe`, `son_jouer`, `musique_jouer` ; 3D `camera3d`, `cube`,
  `sphere`, `lumiere_point`… Référence : [`JEUX.md`](JEUX.md). Tests sans
  écran : `FARI_JEU_SANS_FENETRE=1`, `FARI_SON=silencieux`. Rendu :
  carte graphique ou logiciel (automatique sans vraie carte graphique ;
  option `rendu`, `FARI_JEU_RENDU`, `jeu_rendu()`)
- Maths : `symboles x, y` ; `2x² - 3x + 1`, `√2`, `½`, `n!`, `|x|`,
  `x ≤ 3`, `∈` ; `==` et `<` avec une inconnue font une équation, une
  inéquation ; `resoudre`, `deriver`, `integrer`, `limite`, `matrice`,
  `tracer`… `/` reste décimal (`fraction(1, 3)` ou `⅓` pour l'exact).
  Référence : [`MATHS.md`](MATHS.md)
- Musique : `note("la3")`, `accord("Sol7")`, `gamme("ré dorien")`,
  `morceau("tempo:96 do3 ré mi:2 | sol:4", "piano")`, `jouer`,
  `partition`, `enregistrer(m, "air.mid")`, `piano()`, `accordeur()`,
  `micro_transcrire()`. Tests sans matériel : `FARI_SON=silencieux`,
  `FARI_MICRO=fichier:…`, `FARI_MIDI_ENTREE=fichier:…`. Référence :
  [`MUSIQUE.md`](MUSIQUE.md)
- Science : `30 km/h`, `v en m/s`, `9.81 ± 0.02 m/s²`, `20 °C en K`,
  `constante("G")`, `incertitude_type_a(liste)`, `ecart_normalise(a, b)`,
  `bilan_incertitudes(g)`. Référence : [`SCIENCE.md`](SCIENCE.md) (chimie,
  physique, biologie, médecine, astronomie, données, capteurs : pages à
  part)
- Texte : `"…"` ou `'…'` ; `"{x}"`, `"{x:.2f}"` (formats de Python) ;
  `\n`, `\t`, `\u{E9}` (une autre `\` reste telle quelle) ; brut `r"…"`
  (ni échappement ni `{…}`) ; sur plusieurs lignes `"""…"""` (marge
  commune retirée) ; positions à partir de 1, `t[i] <- "x"` refait le
  texte ; toute fonction de texte est aussi une méthode (`t.majuscules()`,
  `t.regex_teste(motif)`) ; regex du moteur `regex` de Rust (ni `\1` ni
  `(?=…)`) ; `trier_alphabetique` pour l'ordre du dictionnaire ;
  encodages UTF-8, latin-1, Windows-1252, UTF-16. Référence :
  [`TEXTE.md`](TEXTE.md)
- « clef » dans les noms : `d.clefs()`, `d.a_clef(k)`,
  `config_clefs(config)`, `clef_depuis_mdp(mdp, sel)`,
  `generer_clef_aes()`, `rsa_generer_clefs()` (réservé : erreur qui renvoie
  à `hmac_signer`), le réglage `clef_de:` d'un texte musical, l'option
  `clef` d'une piste et le champ `clef` d'un widget de `gui_fenetre`. Les
  anciens noms en « cle » (`cles`, `a_cle`, `config_cles`…) restent acceptés
  partout et font la même chose. Gardent leur nom, parce que des programmes,
  des fichiers ou des bases les contiennent : le champ `cle` de
  `dom_instantane`, le champ `cle_publique_pem` de `ap_acteur_creer` et
  `ap_acteur_info`, et les colonnes `cle_publique_pem` et `cle_privee_pem`
  des bases ActivityPub

### Tout en Rust
Hors système (libc, X11/Wayland, pilotes graphiques), Fari ne compile
plus de C : HTTPS (`web.rs`), SQL (`bd.rs`, Turso), archives zip (deflate,
bzip2, xz, lzma, deflate64, ppmd en Rust ; zstd, seul format encore en C,
n'est pas activé), téléchargement de Chromium (`navigator.rs`), son des
jeux et micro (`jeu/son_pulse.rs`, `jeu/son_alsa.rs` : ni libpulse ni
libasound, même à l'exécution), export FLAC (`flacenc`) et OGG Vorbis
(`vorbis-enc`, port Rust d'aoTuV). Vérifier après un
changement de dépendances :
`cargo tree -e normal -i <crate>` pour `ring`, `aws-lc-sys`, `openssl-sys`,
`libsqlite3-sys`, `zstd-sys`, `bzip2-sys`, `lzma-sys` → aucun ne doit
apparaître.
Particularités de Turso face à SQLite : un fichier ouvert passe en mode
WAL (lisible par SQLite), un `-wal` vide peut rester à côté, et
`AUTOINCREMENT` ajoute une table interne `__turso_internal_seq_*` visible
dans `sqlite_master`.

### État langage : Fari 2.35.0
Types optionnels, messages d'erreur avec suggestions, slice-assign texte,
sockets TCP/UDP, ActivityPub, GUI (dialogues + fenêtre interactive +
layout imbriqué), Agents IA (appel simple, boucle d'outils, multi-agents
persistants), Fari-Navigator complet, shell Fari (`fari --shell`,
`$ commande`, `$(…)`), écran plein `tui_*`, terminal graphique
(`fari --terminal`), dépendances tout en Rust (hors système), jeux vidéo
(2D, 3D, son, manettes, cinq styles d'écriture), son tout en Rust, jeux
fluides sans carte graphique (rendu logiciel), mathématiques (nombres
exacts, notation, calcul formel, équations et inéquations, matrices,
probabilités, courbes), musique (théorie, composition, instruments,
partitions, fichiers, direct), science (grandeurs et incertitudes,
chimie, physique, biologie, médecine, astronomie, données, capteurs), texte
(formats, regex, Unicode, ordre alphabétique, encodages, textes bruts et
sur plusieurs lignes). Outils du dépôt écrits en Fari (`outils/`), dont
`telecharger_sources.fari` qui rapatrie toutes les sources des tables.
Compilation native (`fari compiler`) : sous-ensemble
(arithmétique, variables, conditions, boucles dont `por cadhuna`,
fonctions, listes, dictionnaires et compréhensions, indexation des
textes, premières fonctions prédéfinies, méthodes de texte) en exécutable
statique sans interpréteur, pour Linux x86-64 et ARM64, Windows x86-64 et
macOS ARM64 et x86-64 ;
sous-ensemble typé (`quet x: entier`, `rend entier`, entiers typés
64 bits) commun aux deux modes.
Historique complet et daté : [`CHANGELOG.md`](CHANGELOG.md).

### Défauts connus, pas encore corrigés
Vérifiés avec la 2.34.0 et la 2.35.0.

- **Octets donnés à une fonction de texte** : elle travaille sur le mot
  « Octets(4) » et non sur le contenu. Cela vaut pour `majuscules`,
  `contient`, `remplacer`, les regex, `joindre`, `encoder_url`,
  `xml_vers_chaine`…, pour `"a" + o` et pour `"{o}"`. Convertissez d'abord :
  `octets_vers_texte(o)`.
- **`octets(o)`, avec des octets ou une liste** : rend les octets du texte
  affiché (« Octets(4) », « [1, 2] »).
- **`determinant` et `inverse_matrice`** : une liste simple (`[1, 2, 3]`) ou des
  lignes de longueurs différentes arrêtent Fari brutalement, sans erreur que
  `assaier` puisse attraper. `determinant("abcd")` et `determinant(5)`
  répondent `1.0`.
- **`fibonacci_matriciel(n)` et `fibonacci_liste(n)`** : faux au-delà du nombre
  `fibonacci(92)`. `fibonacci(n)` est juste.
- **`mersenne_premiers(n)`** : ne finit pas si `n` est négatif ; donne un `7` en
  trop à partir de `n = 67`.
- **`json_texte` et les autres fonctions JSON** : ne finissent pas avec une liste
  ou un dictionnaire qui se contient.
- **Ensembles, `unique` et clefs d'un dictionnaire** : deux fonctions différentes
  y sont confondues.

### Reste à faire (idées, ordre libre)
- Bugs de design mineurs à préciser au fil de l'eau
- Perf : bytecode (VM) si on veut aller plus loin que le gain d'interprète
  actuel (slots de variables statiques écartés — risque élevé vs gain
  incrémental)
- Bibliothèque standard : compléter algo/texte/math/dates, cohérence des
  noms
- Le navigateur ne reçoit plus que de la **maintenance** (corrections),
  pas de features

---

## Projet : Fari-Navigator (pur Rust, CDP)

### Objectif
Permettre à Fari de piloter un navigateur web réel (moteur Blink) sans
recompiler Blink. **Pur Rust** : Fari lance le Chromium système et le
contrôle directement via le **Chrome DevTools Protocol** (crate
`headless_chrome`). Aucun Electron, aucun Node, aucun programme JavaScript.
Doc complète : `NAVIGATOR.md`.

### Architecture
- `src/builtins/navigator.rs` — client CDP **synchrone** (`headless_chrome`),
  session (Browser + onglet) thread-local, lancée paresseusement.
- Navigation/clic/saisie via commandes CDP natives ; lecture/écriture de DOM
  via un court fragment JS *comme donnée* (l'API DOM est en JS).
- Chromium : `FARI_NAVIGATOR_CHROME` (défaut `/usr/bin/chromium`, ou `auto` :
  Fari télécharge lui-même un Chromium, révision figée 1095492, Linux x86_64,
  ~160 Mo, en cache dans `~/.local/share/headless-chrome/`),
  `FARI_NAVIGATOR_HEADLESS=0` pour une fenêtre visible.

### Syntaxe Fari (implémentée)
Forme bareword (façon Serments) — instruction impérative :
```
visita "https://exemple.com"
atende cargament
atende "#resultats"       # attend un élément dynamique (lève si délai dépassé)
lit titre                 # verbe de requête : lit ET affiche le titre
clic "#boton"
escriu "#camp" "tèxte"
```
Forme fonction (composable, renvoie une valeur) : `quet t <- lit("titre")`,
`visita("url")`, etc. Détails et gardes : `NAVIGATOR.md`.

### Verbes (~84) — **Navigateur complet**
Interaction : `survoler`/`focaliser`/`selectionner`/`cocher`/`soumettre`/`touche`/`taper`.
Navigation : `retour`/`avancer`/`recharger`. Requêtes : `element_existe`/`compter_elements`/
`visible`/`valeur`/`html`/`attribut`/`attributs`/`textes`. Attentes : `atende_url`/
`atende_texte`/`atende_absent`. Dialogues : `dialogue(action[, texte])`.
Page : `visita`/`atende`/`lit`/`clic`/`escriu`/`captura`/`depausa`/`navigateur_fermer`.
Données : `executa(code)` (JS → valeur JSON), `requetes([filtre])` (URL ressources).
Onglets : `onglet_nouveau([url])`/`onglet(n)`/`onglets()`/`onglet_fermer()`.
Réseau (observation) : `reseau_ecouter()`+`atende_requete(motif[, ms])` (requêtes) ;
`reponse_ecouter([motif])`+`atende_reponse(motif[, ms])`+`reponses([f])` (corps de réponses).
Réseau (interception modificatrice, Fetch CDP) : `bloquer(motif)` /
`rediriger(motif, url)` / `substituer(motif, corps[, type])` /
`authentifier(utilisateur, motdepasse)` (auth HTTP Basic/Digest). Export
`har(chemin)` (HAR 1.2 corrélé requête↔réponse : méthode/en-têtes/cookies de requête
+ minutages réels `ResourceTiming` ; `reseau_ecouter`+`reponse_ecouter`).
Enregistrement : `enregistrer(dossier, duree_ms[, max_largeur])` (screencast → JPEG) ;
`video(dossier, sortie[, ips])` (assemblage pur Rust : `.avi` AVI/MJPEG ou `.mp4`/`.mov`
ISO-BMFF/MJPEG) ; `anime(sortie, duree_ms[, max_largeur[, ips]])` (APNG animé pur Rust) ;
`diff(image_a, image_b[, options])` (comparaison PNG pixel à pixel, codec PNG pur Rust ;
`options` dict : `tolerance`, `ignorer` zones). Montage : `montage(sortie, sources[, ips])`
(coupe/concat/hold ; source = dossier ou `[dossier, debut, fin, repeter]`). Curseur :
`curseur(x, y)`/`curseur(selecteur)` + `curseur_cacher()` +
`curseur_trajet(etapes, dossier[, images_segment])` (trajet scénarisé : dict
`{point|selecteur, pause, clic}`). DOM : `dom_structure([sel])` + `dom_diff(a, b)`
(→ `{ajouts, retraits, identique}`) + `dom_surligner(avant[, couleur])` (surligne les
éléments apparus) + `dom_instantane([sel])` (positionnel) + `dom_fantomes(avant[, couleur])`
(marqueurs des éléments retirés) + `dom_effacer_marques()`. Rapport :
`rapport(sortie, avant, apres[, options])` (HTML autonome images+diff+DOM). Empreintes
et scénarios de curseur passent par `ecrire_json`/`lire_json`.
Cookies : `cookies()`/`cookie(nom)`/`cookie_mettre(nom, val)`. localStorage :
`stockage(clef)`/`stockage_mettre(clef, val)`. Défilement : `desfila(x, y)`/`desfila_vers(sel)`.
PDF : `pdf(chemin[, options])` — `options` = `vrai` (paysage) ou dict
`{paysage, format, marge…, echelle, arriere_plan, entete, pied}` (headless requis).
Émulation : `emuler(appareil)` (presets : iPhone 15/SE/Pro Max, iPad/Pro/Mini, Pixel,
Galaxy, Nexus, Surface, Bureau ; suffixe « paysage ») ou
`emuler(largeur, hauteur[, mobile[, echelle]])` + `emuler_reinit()`.
Géoloc/permissions : `permetre(nom…)` (grantPermissions) + `geolocaliser(lat, lng[, prec])`.
Glisser-déposer : `glisser(source, cible)` (synthèse DnD HTML5). Cadres :
`cadres()` (liste) ; `cadre_executa(cadre, code)` + `cadre_lit(cadre, sous_sel)`
(JS dans un `<iframe>` via monde isolé CDP — same-origin **et** cross-origin) ;
`cadre_visita(cadre, url)` (navigation ciblée) ; `atende_cadre(cadre, sous_sel[, ms])`
(contenu asynchrone).
Erreurs → *Sagrament rompu*. `captura(chemin[, pleine])` (`pleine` → toute la page).
`escriu` efface avant saisie (setter natif). `depausa` = upload. `executa` :
accolades JS à **doubler** (`{{`/`}}`) ; `requetes`/atende_requete via http(s).

### État actuel
**Complet** — statut inchangé depuis sa clôture, ne reçoit plus que des
corrections de bugs (voir [`CHANGELOG.md`](CHANGELOG.md)). Historique de
développement verbe par verbe (avec vérifications live) : voir la section
Fari-Navigator du changelog.

**Comment reprendre concrètement (si un jour on retouche le navigateur) :**
- Verbes dans `src/builtins/navigator.rs` ; dispatch dans `src/builtins/mod.rs` ;
  bareword (verbes d'action) dans `parser.rs` `parse_stmt` (liste `for kw in &[...]`) ;
  tests dans `tests/navigator.rs` (pattern `assert_reconnu` avec `NO_CHROME`).
- Appels CDP hors API haut-niveau : `tab.call_method(Module::Methode {…})` avec
  `use headless_chrome::protocol::cdp::{Emulation, Browser::{GrantPermissions, PermissionType}}`
  (structs générées dans `target/*/build/headless_chrome-*/out/protocol.rs`).
- **Test live** : `FARI_NAVIGATOR_CHROME=auto FARI_NAVIGATOR_HEADLESS=1 ./target/release/fari script.fari`
  (Chromium en cache `~/.local/share/headless-chrome/`). Pour le réseau/géoloc :
  `python3 -m http.server 8899 --bind 127.0.0.1` (fetch/cookies/geoloc exigent
  http(s) ou localhost — contexte sécurisé).
- ⚠ Éviter `pkill -f chrom*`/`http.server` (le motif matche le shell → SIGTERM) :
  tuer par PID explicite. Toujours `navigateur_fermer()` en fin de script.

### Invocation recommandée pour les sessions Claude Code
`read Fari.md then let's work`
