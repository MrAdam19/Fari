# Fari.md

## Contexte général

Fari est un langage de script interprété conçu par Adam, dont la syntaxe
s'inspire du vieux français (Serments de Strasbourg, 842 AD), le plus
ancien texte proto-français conservé.

**Réécriture complète et fonctionnelle en Rust** (l'ancienne version
Python `fari_ultime2.py` est dépassée — ne plus s'y référer).

### Emplacement & build
- Code : `/home/adampinaud/fari/` (dépôt git, branche `master`, poussé
  sur `github.com/MrAdam19/fari.git`)
- Build : `cargo build --release` → binaire `target/release/fari`
- REPL : `cargo run`
- Fichier : `cargo run -- fichier.fari`
- Tests : `cargo test --release` (59 tests, tous verts)
- Suite Fari : `./target/release/fari tests/fari/regression.fari`
  → doit afficher « ✓ TOUS LES TESTS PASSENT »

### Consigne importante
Toujours viser la qualité et la complétude **maximales**, jamais une
version minimale. Rust idiomatique et performant. Ajouter des tests de
régression pour chaque fonctionnalité/correction (dans
`tests/fari/regression.fari` ET `tests/*.rs`).

### Architecture (src/)
- `lexer.rs` — tokeniseur
- `parser.rs` — parser récursif ligne par ligne → AST (2067 lignes)
- `ast.rs` — types AST : Stmt, Expr, AssignTarget, BinOp, UnOp
- `interpreter.rs` — évaluation de l'AST, environnements
- `value.rs` — enum Value (Null, Bool, Int, Float, Str, List, Dict, Set,
  Queue, Stack, Instance, Func, Bytes)
- `error.rs` — FariError, Signal (Return/Break/Continue)
- `main.rs` — REPL + chargement de fichier
- `builtins/` — ~400 fonctions natives (algo, io, math, methods, system,
  text, mod)

### Syntaxe (résumé)
- Déclaration : `quet x <- 42` (aussi `que` / `soit`) ; augmentée :
  `x +<- 1`, `lst[i] *<- 2`
- Affichage : `dist("txt")` ou `dist x`
- Condition : `si cond: … / altresi si … / altresi: … / ci fine` ;
  inline : `si cond: body`
- Boucles : `in quant cond: …` / `de i <- 1 jusques a 10: …` /
  `por cadhuna v in liste: …` (+ destructuration :
  `por cadhuna cle, val in dict:`) — fin par `ci fine`
- Fonction : `savir nom(a, b=defaut): … ci fine` ; lambda :
  `savir(x): expr`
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
- Affectation de tranche (2.13) : `lst[a..b] <- iterable` (pas==1
  splice, pas≠1 1-à-1)
- Import : `querre "fichier.fari"`
- Index base-1 pour positif (`lst[1]`=premier), négatif standard
  (`lst[-1]`=dernier)
- `ci fine` obligatoire pour tout bloc multi-lignes (sauf inline
  `si cond: body`)

### État actuel : Fari 2.13 (dernier commit cc97589)
Dernières corrections :
- Précédence puissance/unaire : `-2 ** 2 == -4` (convention math),
  `2 ** -1 == 0.5`
- Affectation de tranche sur listes : `lst[a..b] <- v` (+ bornes
  négatives, cibles composées `obj.attr[a..b] <- v`, sous-listes via
  Rc partagé)

### Reste à faire (idées, ordre libre)
- Threads / concurrence
- Sockets / réseau (au-delà du client HTTP déjà présent)
- Affectation de tranche sur texte (via réécriture de variable ; texte
  immuable)
- GUI, agents IA, ActivityPub
- Bugs de design mineurs à préciser au fil de l'eau

---

## Projet : Fari-Navigator (Electron + Blink)

### Objectif
Permettre à Fari de piloter un navigateur web réel — via le moteur
Blink — sans avoir à recompiler Blink lui-même. Approche inspirée de
Brave, qui construit ses propres fonctionnalités par-dessus Blink/
Chromium plutôt que de réécrire le moteur de rendu.

### Architecture proposée
- Un processus **Electron** (Node.js + Chromium/Blink) tourne en
  arrière-plan et expose un petit serveur local (WebSocket ou HTTP).
- **Fari** (interpréteur Rust) envoie ses commandes, en syntaxe façon
  Serments, à ce serveur.
- Electron traduit ces commandes en actions réelles sur la page
  (navigation, lecture du DOM, clics, saisie de texte, etc.).

### Syntaxe Fari (implémentée)
Forme bareword (façon Serments) — instruction impérative :
```
visita "https://exemple.com"
atende cargament
lit titre                 # verbe de requête : lit ET affiche le titre
clic "#boton"
escriu "#camp" "tèxte"
```
Forme fonction (composable, renvoie une valeur) : `quet t <- lit("titre")`,
`visita("url")`, etc. Détails et gardes : `navigator/README.md`.

### Fichiers (implémentés)
- `navigator/fari_navigator.js` — côté Electron : serveur WebSocket + exécution
  des actions ; `navigator/package.json` + `navigator/README.md`.
- `src/builtins/navigator.rs` — client WebSocket synchrone (`tungstenite`),
  builtins `visita`/`atende`/`lit`/`clic`/`escriu`/`navigateur_fermer`.

### Décisions actées
- Transport : **WebSocket** (bidirectionnel/événementiel > HTTP).
- Protocole : `{"cmd","args":[…]}` → `{"ok":true,"result":…}` | `{"ok":false,"error":…}` ;
  erreurs remontées en *Sagrament rompu*.
- Sessions multiples (onglets/fenêtres) : encore à faire.

### État actuel
Prototype **fonctionnel** de bout en bout (moteur Blink réel) : les 6 verbes
marchent, en forme fonction ET en sucre bareword. Tests : `tests/navigator.rs`.
Pistes suivantes : multi-onglets, capture d'écran, attente d'événements réseau,
`atende` sur sélecteur (déjà supporté côté JS).

### Invocation recommandée pour les sessions Claude Code
`read Fari.md then let's work`
