# Compilation native — `fari compiler`

`fari compiler` fait d'un programme Fari un **exécutable natif autonome** :
le programme tourne sans interpréteur, sans Fari installé, sans aucune
bibliothèque du système (exécutable statique ; sous macOS, seulement la
bibliothèque du système, qu'Apple impose). L'interpréteur reste le mode
normal de Fari : la compilation accepte un **sous-ensemble** du langage, qui
s'agrandira, et refuse clairement le reste.

```sh
fari compiler bonjor.fari -o bonjor     # produit ./bonjor
./bonjor
fari compiler bonjor.fari --ir          # montre la représentation intermédiaire
fari compiler bonjor.fari --cible linux-aarch64 -o bonjor-arm   # pour un Linux ARM64
fari compiler bonjor.fari --cible windows-x86_64                 # produit bonjor.exe
fari compiler bonjor.fari --cible macos-aarch64 -o bonjor-mac    # pour un Mac à puce Apple
```

Options :

| Option | Effet |
|---|---|
| `-o fichier` | nom de l'exécutable (par défaut : le nom du programme sans `.fari`) |
| `--ir` | affiche l'IR au lieu de produire l'exécutable |
| `--cible système` | système visé : `linux-x86_64`, `linux-aarch64` (ARM64 : Raspberry Pi 64 bits, serveurs ARM…), `windows-x86_64`, `macos-aarch64` (Mac à puce Apple) ou `macos-x86_64` (Mac à processeur Intel) ; par défaut, celui de la machine |
| `--autonome` | exige un exécutable **sans runtime** (niveau 4 : Linux et Windows x86-64 ; pas encore macOS) ; sinon, refus avec la première construction qui l'empêche |
| `--socle [fichier]` | exige le socle (la runtime incluse), éventuellement ce fichier (voir plus bas) |

Sans `--autonome` ni `--socle`, le mode est choisi tout seul : sans runtime
quand tout le programme le permet (Linux et Windows x86-64), le socle
sinon (et toujours pour macOS, pour l'instant). Le compilateur
écrit le mode retenu en une ligne sur la sortie d'erreur, avec la raison
quand ce n'est pas le niveau 4 :

```
fari compiler : mode autonome (niveau 4, sans runtime)
fari compiler : mode socle (runtime incluse) — sans runtime impossible : [prog.fari] Ligne 1 — « t » n'a pas de type : …
```

## Ce qui se compile

- **Valeurs** : entiers (sans limite, comme dans l'interpréteur : `2 ** 200`
  est exact), réels, textes, booléens, `nul`.
- **Opérations** : `+ - * / // % **`, moins unaire, comparaisons
  (`= != < > <= >=`, et `≤ ≥ ≠`), `et`, `ou`, `non`, `a si c autrement b`,
  textes interpolés `"n = {n}"`.
- **Instructions** : `dist`, `quet x <- …`, `x <- …`, `si … altresi si …
  altresi … ci fine`, `in quant`, `de i <- a jusques a b [pas p]`,
  `por cadhuna x in valeur` (aussi `por cadhuna a, b in …`), `cessar`,
  `avant`, `rendre`, `lever`.
- **Compréhensions** : `[x * 2 por cadhuna x in l si x > 0]`. Comme dans
  l'interpréteur, `por cadhuna` et les compréhensions parcourent les
  éléments pris au départ (une liste modifiée pendant le parcours ne change
  pas les tours) ; un texte se parcourt caractère par caractère.
- **Fonctions** : `savir f(a, b): … ci fine`, récursives ou non, avec ou sans
  annotations de type, avec des **valeurs par défaut** (`savir f(a, b <- 2)`
  ou `b = 2`). Comme dans l'interpréteur, une valeur par défaut est calculée
  à chaque appel, dans l'ordre des paramètres, par la fonction appelée : elle
  voit les paramètres précédents et les variables du niveau principal
  définies avant la fonction (leur valeur à la définition) ; une erreur
  sans ligne prend celle de l'appel. Pour un paramètre annoté, elle est
  vérifiée comme un argument (« 'f' : valeur par défaut de 'n' — type
  'entier' attendu… »). Un paramètre sans valeur par défaut après un
  paramètre qui en a une est refusé.
- **Fonctions comme valeurs** : une fonction du programme se range dans
  une variable, une liste ou un dictionnaire, se passe en argument et se
  rend (`quet g <- f`, `[f, g]`, `rendre f`) ; les **fonctions anonymes**
  (`savir(x): x * 2`, ou à bloc : `quet f <- savir(x): … ci fine`) et les
  fonctions **définies dans un bloc ou dans une fonction** sont des
  valeurs créées à l'exécution. Comme dans l'interpréteur, une telle
  fonction reçoit, à sa création, une **copie** des variables visibles
  qu'elle emploie : une variable changée ensuite ne la change pas, mais
  une liste ou un dictionnaire copié est le même objet, partagé. Une
  valeur s'appelle par son nom (`g(1)`), ou après une expression
  (`table["double"](21)`, `faire(3)(4)`) ; une variable qui ne contient
  pas de fonction donne « 'entier' n'est pas appelable. ». Une variable
  qui porte le nom d'une fonction prédéfinie est appelée si elle contient
  une fonction, et la prédéfinie l'est sinon. Le type d'une fonction est
  `savir`, elle s'affiche `<savir>`, et deux fonctions ne sont égales que
  si c'est la même (`f == f`). Les erreurs de l'appel lui-même (trop
  d'arguments, paramètre manquant ou de mauvais type) sont celles de
  l'interpréteur, à la ligne de l'appel.
- **Erreurs** : `assaier: … si damno e: … finalement: … ci fine`. Comme
  dans l'interpréteur, le corps a sa portée ; toute erreur va au
  `si damno` (un seul par bloc), où `e` reçoit son message, sans la ligne
  ni la suggestion ; `finalement` s'exécute à toute sortie (fin normale,
  erreur, `rendre`, `cessar`, `avant`), et une erreur ou une sortie venue
  de lui l'emporte. Un `cessar` hors boucle n'est pas une erreur : aucun
  `si damno` ne l'attrape. La pile épuisée ne s'attrape pas, dans aucun
  des deux modes.
- **Listes** : `[1, "a", [2]]`, lecture `l[i]` (index négatifs compris),
  tranches `l[a..b pas p]`, affectation `l[i] <- v`, `l[i] +<- v` et
  `l[a..b] <- [...]`, toutes les méthodes (`.ajouter()`, `.inserer()`,
  `.pop()`, `.trier()`, `.joindre()`, `.sous_liste()`…), `+` et `*`,
  égalité et ordre, annotation `liste`. Une liste est partagée comme dans
  l'interpréteur : la modifier par une variable se voit par les autres.
- **Listes typées** : `liste[entier]`, `liste[reel]`, `liste[bool]`,
  `liste[texte]` (variables, paramètres, valeurs par défaut, `rend`), avec
  les règles et les messages de l'interpréteur (voir [`Fari.md`](Fari.md)) :
  une liste neuve naît typée à l'endroit annoté, le type vit sur la liste
  et chaque ajout est vérifié. Une fonction employée comme valeur
  (fermeture, variable, `h[1](…)`) emporte les types de ses paramètres :
  une liste créée par un argument y naît typée aussi. Listes imbriquées
  (`liste[liste[entier]]`…) : mêmes règles et mêmes messages que
  l'interpréteur, à chaque niveau. Les listes qu'une expression crée sont
  marquées dès leur création (le compte de références est alors exact) ;
  elles prennent leur type en arrivant à leur place (`NaitreListe`, ou le
  service qui écrit dans la liste : `ajouter`, `m[i] <-`, tranche…), ou
  perdent leur marque si la place n'est pas typée. Sans runtime
  (niveau 4), les opérations de base sur `liste[T]` et sur les listes de
  listes : voir [Listes sans runtime](#listes-sans-runtime) et
  [Listes de listes](#listes-de-listes).
- **Dictionnaires typés** : `dict[texte, entier]`,
  `dict[texte, liste[reel]]`…, avec les règles et les messages de
  l'interpréteur (voir [`Fari.md`](Fari.md)). Un dictionnaire neuf en route
  vers une place typée est marqué comme une liste neuve ; il prend son type
  à la même instruction (`NaitreListe`, dont le code de type dit s'il
  s'agit d'une liste ou d'un dictionnaire). Il retient la première clé qui
  n'est pas un texte (`DictNoterCle`), car les clés deviennent des textes
  avant d'être rangées. Sans runtime (niveau 4) : voir
  [Dictionnaires sans runtime](#dictionnaires-sans-runtime).
- **Indexation des textes** : `t[i]`, `t[a..b pas p]` (par caractères, pas
  par octets), et `t[i] <- "x"`, `t[a..b] <- "xy"`, qui refont le texte et
  le réaffectent à la variable ou à l'élément de liste.
- **Appartenance** : `x in l`, `x non in l` (et `∈`, `∉`) : un élément égal
  dans une liste, une clé d'un dictionnaire, ou le texte affiché de `x` dans
  un texte.
- **Dictionnaires** : `{"a": 1, 2: "b"}` (la clé est le texte affiché de la
  valeur donnée, comme dans l'interpréteur : `d[1]` et `d["1"]` sont la
  même entrée), lecture `d[clef]`, affectation `d[clef] <- v`, toutes les
  méthodes (`.clefs()`, `.valeurs()`, `.paires()`, `.obtenir()`,
  `.retirer()`, `.mettre_a_jour()`…), égalité (dans n'importe quel ordre),
  parcours des clés (`por cadhuna k in d`) ou des paires
  (`por cadhuna k, v in d`), compréhensions `{k: v por cadhuna …}`,
  annotation `dict`. L'ordre des clés est celui de l'interpréteur (ordre
  d'insertion).
- **Fonctions prédéfinies** (et leurs autres noms : `len`, `str`,
  `sort`…) : `longueur`, `type`, `texte`, `entier`, `reel`, `abs` (et
  `|x|`), `min`, `max`, `somme`, `trier`, `inverser`, `joindre`,
  `diviser`, `majuscules`, `minuscules`, `remplacer`, `intervalle`,
  `copie_profonde` ; les tests `est_neant`, `est_entier`, `est_reel`,
  `est_texte`, `est_liste`, `est_dict`, `est_bool`, `est_nombre`,
  `est_pair`, `est_impair`, `est_positif`, `est_negatif`, `est_mersenne`,
  `est_annee_bissextile`, `est_lettres`, `est_chiffres`,
  `est_alphanumerique`, `est_espaces`, `est_majuscules`, `est_minuscules`,
  `est_ascii` ; `entree` (`saisir`), `lire` et `ecrire` (avec leurs
  encodages : `"latin-1"`, `"windows-1252"`, `"utf-16"`…). Mêmes
  résultats et mêmes messages d'erreur que l'interpréteur : les calculs sur
  les textes et les encodages sont partagés avec lui (`fari-commun`). Une
  fonction définie dans le programme garde la priorité sur une fonction
  prédéfinie de même nom ; un nom ni défini ni prédéfini est, comme dans
  l'interpréteur, l'erreur « Fonction 'x' inconnue. » quand l'appel
  s'exécute.
- **Fonctions qui prennent une fonction** : `filtrer`, `cartographier`
  (`mapper`, `appliquer`, `aplat_transformer`), `reduire` (avec ou sans
  valeur de départ), `partition`, `trier_par` et `trier(l, f)`,
  `prendre_tant_que`, `grouper_par`, `compter_si`, `tout` (`tous`),
  `aucun`, `certains` (`quelques`) — ces trois-là aussi sans fonction —,
  `memoiser_auto` (`appliquer_memo`, `cache_appeler`), `si_alors`,
  `repeter_appliquer`, `est_savir` ; `composer` et `currifier` donnent le
  message de l'interpréteur. Comme dans l'interpréteur, elles parcourent
  les éléments pris au départ, et une erreur de la fonction rappelée
  arrête tout, avec sa ligne.
- **Fonctions numériques** (celles que le module de mathématiques de
  l'interpréteur applique aux nombres ordinaires) : `sin`, `cos`, `tan`,
  `asin`, `acos`, `atan`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`,
  `atanh` (et leurs autres noms : `sinus`, `arcsin`, `argsh`…), `exp`,
  `ln`, `log` (en base 10 ou dans la base donnée, exact entre entiers :
  `log(1000)` vaut 3), `log10`, `log2`, `racine` (`sqrt`), `signe`,
  `plancher`, `plafond`, `arrondir` (`round`), `troncature`,
  `partie_fractionnaire`, `atan2`, `puissance`, `pi()`, `e()`, `clamp`,
  `modulo`, `pgcd`, `ppcm`, `est_premier` (entiers sans limite compris),
  `factorielle` (et `n!`), `binomial`. Une liste est traitée terme à
  terme ; un booléen ou un texte qui se lit comme un nombre compte comme
  ce nombre. Les calculs délicats (primalité, factorielle, fonction Γ,
  logarithme des entiers sans limite, arrondis) sont ceux de
  l'interpréteur, partagés par `fari-commun` (option `nombres`). Les
  fonctions réelles non exactes (trigonométriques, hyperboliques et leurs
  réciproques, `exp`, `ln`, `log10`, `log2`, `atan2`, et `**` entre
  réels) sont celles de musl écrites en Rust (crate `libm`), dans
  `fari-commun` : le même code dans les deux modes et sur tous les
  systèmes, donc les mêmes résultats au bit près (avant, l'interpréteur
  prenait la bibliothèque du système : glibc, MinGW ou Apple). Entre deux
  réels, `log` en base 10 ou 2 est `log10` ou `log2` (exacts sur leurs
  puissances : `log(1000.0)` vaut exactement 3), sinon `ln(x) / ln(b)`. Un
  résultat complexe (`racine(-4)`, `ln(-1)`, `asin(2)`) n'est pas encore
  pris en charge (voir plus bas).
- **Hasard** : `aleatoire`, `aleatoire_entier`, `melanger`, `choisir`,
  `aleatoire_choix_pondere`, `aleatoire_echantillon`,
  `aleatoire_uniforme`, `aleatoire_gaussien`, `aleatoire_exponentiel`,
  `alea_uniforme`, `alea_normale`, `alea_exponentielle` (avec le nombre
  de tirages) et `aleatoire_graine`. Le générateur est celui de
  l'interpréteur (xoshiro256++, dans `fari-commun`) : après
  `aleatoire_graine(n)`, le programme compilé tire exactement la même
  suite. Sans graine, il est semé par le hasard du système.
- **Système** : `attendre`, `arguments` (`args_ligne`), `sortir`
  (`quitter`), `erreur` (`lever_erreur`), `variable_systeme` (`env_var`),
  `env_contient`, `env_obtenir_tout`, `env_definir`, `env_supprimer`,
  `systeme_os`, `systeme_machine` (`systeme_processeur`), `fari_version`,
  `timestamp`.
  Sous Windows, les noms des variables d'environnement ne distinguent pas
  les majuscules : `env_contient("path")`, `env_var("path")` et
  `env_definir("path", …)` touchent la variable `Path`. En revanche, les
  clés du dictionnaire de `env_obtenir_tout()` gardent la vraie casse du
  système (`Path`, et non `PATH`) : `env_obtenir_tout()["PATH"]` est une
  erreur sous Windows. Pour lire une variable, préférez `env_var`. Il en
  va de même dans l'interpréteur.
- **Noms libres** : un nom défini nulle part dans le programme donne,
  comme dans l'interpréteur, l'erreur « Variable 'x' inconnue. » quand il
  est lu, avec la même suggestion (« Vouliez-vous dire « compteur » ? »).
  `∞` (et `infini`) est l'infini réel. Les constantes exactes `π`, `e`,
  `τ`, `φ`, le nombre complexe `i` et les fonctions usuelles employées
  comme valeurs (`f <- sin`) ne sont pas encore compilés.
- **Méthodes des textes** : `.majuscule()`, `.minuscule()`,
  `.capitaliser()`, `.commence_par()`, `.finit_par()`, `.contient()`,
  `.supprimer_espaces()` (et `_debut`, `_fin`), `.longueur()`,
  `.trouver()`, `.compter()`, `.repeter()`, `.rembourrer()`,
  `.sous_chaine()`, `.est_numerique()`, `.est_vide()`, `.inverser()`
  (et leurs noms anglais : `.upper()`, `.strip()`, `.find()`…), et les
  méthodes qui sont des fonctions prédéfinies déjà compilées :
  `.majuscules()`, `.minuscules()`, `.remplacer()`, `.diviser()`,
  `.est_lettres()`… Une méthode inconnue donne l'erreur de
  l'interpréteur, avec sa suggestion (« Vouliez-vous dire
  « majuscule » ? »).

- **Modules** (`querre "m"`, `querre "m" comme M`, `querre a, b de
  "m"`) : chaque module est lu et intégré au programme compilé, qui n'a
  plus besoin de ses fichiers. Mêmes règles que l'interpréteur : le module
  est cherché à côté du fichier qui l'importe, il s'exécute une seule fois
  (à son premier `querre`), il ne voit pas les variables du fichier qui
  l'importe, et ses fonctions voient ses noms. Un module absent, une
  erreur de syntaxe dans un module ou un import circulaire sont des
  erreurs de compilation. `M.x`, `M.f(…)`, `M.x <- v` et `M.f` comme
  valeur se compilent. Pas encore : `querre` dans un bloc ou une fonction,
  `M` employé comme une valeur (`dist M`), l'affectation d'une variable
  typée ou d'une fonction de module (`M.n <- 2`), une fonction de module
  qui lit ou affecte une variable du module définie après elle (refusé
  aussi pour les fonctions du programme), et un module qui
  emploie une variable que seul le programme qui le charge définit.

Les messages d'erreur sont **les mêmes** que ceux de l'interpréteur, avec
le même fichier (celui du module pour une erreur dans son code) et la
même ligne :

```
✦ Sagrament rompu — [calcul.fari] Ligne 3 — Division par zéro.
```

Le code de sortie aussi : 0 en cas de succès, 1 après une erreur, 141 si
la sortie est un tuyau fermé (`./programme | head`).

### Pas encore pris en charge

`archet`, les autres fonctions prédéfinies (`sha256`,
`arrangements`, `alea_poisson`…), les attributs (`objet.nom`), les
fractions exactes, la mise en forme `{x:.2f}`, le shell. Le compilateur le
dit, avec la ligne :

```
✦ Compilation impossible — [prog.fari] Ligne 1 — la fonction prédéfinie « sha256 » : pas encore pris en charge par la compilation (l'interpréteur l'exécute : « fari programme.fari »).
```

Les méthodes de texte qui appellent une fonction prédéfinie pas encore
compilée (`t.titre()`, `t.regex_teste(m)`…), les **méthodes des entiers
sans limite** (`n.est_premier()`…) et `intervalle` avec des textes, `∞`
ou des entiers sans limite (intervalles musicaux comme
`intervalle("3M")`, ensembles de nombres comme `intervalle(0, ∞)`),
les résultats complexes des fonctions numériques (`racine(-4)`,
`ln(-1)`, `asin(2)`, que l'interpréteur calcule en nombres complexes),
`somme(f, a, b)` (une série, du module de mathématiques),
`partition("do ré mi")` (une partition musicale) et une prédéfinie pas
encore compilée appelée par une variable de même nom qui ne contient pas
de fonction ne sont pas encore pris en charge non plus. Le programme se compile (ce qui
est fait dépend des valeurs, connues seulement à l'exécution), mais il
s'arrête à cet appel avec un message clair et la ligne :

```
✦ Sagrament rompu — [prog.fari] Ligne 3 — la méthode « .titre() » d'un texte : pas encore prise en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).
```

### Le langage de base, pas les modules spécialisés

La compilation vise le **langage de base** : valeurs, opérations,
instructions, fonctions, listes, dictionnaires, textes, erreurs, et les
fonctions prédéfinies générales. Les modules spécialisés (grandeurs avec
unités et chimie, mathématiques symboliques et courbes, musique, jeux
vidéo) ne sont pas compilés, et ce n'est pas prévu :

- ils sont bien plus gros que la runtime : environ 39 000 lignes pour la
  science, 24 000 pour la musique, 13 000 pour les mathématiques et 12 000
  pour les jeux, contre 4 500 pour la runtime et 1 200 pour `fari-commun`.
  Les jeux reposent en plus sur de grosses bibliothèques (fenêtres, son,
  rendu). Les mettre dans le socle le rendrait aussi lourd que
  l'interpréteur ;
- leurs valeurs (grandeurs, expressions symboliques, notes, matrices)
  sont celles de l'interpréteur ; il faudrait les réécrire pour la
  runtime, ou partager leur calcul comme `fari-commun` le fait pour les
  textes, en gardant exactement les mêmes résultats et messages ;
- pour distribuer un tel programme, `fari --empaqueter programme.fari`
  produit déjà un exécutable autonome qui contient l'interpréteur.

## Le sous-ensemble typé

Une variable ou un paramètre annoté `entier`, `reel`, `bool` ou `texte` est
**typé** : sa valeur est vérifiée à la déclaration (ou à l'appel) **et à
chaque affectation**. Une fonction peut annoncer le type de son résultat :

```
savir fib(n: entier) rend entier:
    si n < 2:
        rendre n
    ci fine
    rendre fib(n - 1) + fib(n - 2)
ci fine

quet total: entier <- 0
```

Un `entier` typé tient sur **64 bits**. Un calcul typé qui en sort est une
erreur claire, dans les deux modes (interprété et compilé) :

```
✦ Sagrament rompu — [prog.fari] Ligne 3 — Dépassement : 9223372036854775807 + 1 ne tient pas dans un entier de 64 bits (entier typé).
```

Un calcul est typé quand ses deux opérandes sont des entiers typés (ou un
entier typé et un nombre entier écrit en chiffres). La variable d'une boucle
`de i: entier <- a jusques a b:` est un entier typé. Sans annotation, rien ne
change : les entiers grandissent sans limite comme avant. Dans le REPL et le
shell interactif, une variable typée le reste d'une entrée à l'autre (une
entrée qui échoue en route ne laisse pas de type à ses variables).

Dans le programme compilé, les valeurs typées vivent dans les registres du
processeur et leurs calculs sont des instructions machine directes (avec un
test de dépassement), sans passer par la runtime.

## Ce que la compilation vérifie en plus

L'interpréteur a une **portée dynamique** : une fonction qui lit un nom
qu'elle n'a pas défini le cherche chez ses appelants. Le programme compilé a
une portée lexicale. Pour que les deux se comportent **exactement** pareil,
le compilateur refuse les programmes où la différence pourrait se voir, et
explique quoi changer :

- une fonction ne lit, en plus de ses paramètres et de ses variables, que
  des variables **définies avant elle au niveau principal**. Elle en reçoit
  une copie, prise au moment de sa définition, comme dans l'interpréteur ;
- une fonction anonyme, ou définie dans un bloc ou une fonction, ne lit,
  en plus des siens, que des noms **visibles là où elle est créée** (elle
  en reçoit une copie). Elle ne s'appelle pas elle-même par son nom :
  l'interpréteur ne le trouverait que si le bloc qui l'a créée est encore
  en cours. Une fonction qui s'appelle elle-même se définit au niveau
  principal ;
- une fonction qui affecte un nom qu'elle n'a pas déclaré
  (`z <- 1` sans `quet z`) n'est acceptée que si ce nom n'existe nulle part
  ailleurs et que la fonction ne peut pas être rappelée pendant qu'elle
  s'exécute (récursion, ou appel d'une valeur fonction). Sinon,
  l'interpréteur pourrait modifier la variable d'un appelant : il faut
  écrire `quet z <- 1` ;
- une fonction est appelée, ou employée comme valeur, **après sa
  définition**, appels indirects compris ;
- une fonction du niveau principal y est définie une seule fois, et aucune
  variable ne porte son nom ;
- dans une fonction, un appel `longueur(l)` dont le nom est aussi celui
  d'une variable ailleurs dans le programme (alors invisible ici) est
  refusé si le programme a des valeurs fonctions : l'interpréteur
  appellerait la variable d'une fonction appelante si elle en contenait
  une ;
- la condition d'un `in quant` ne lit pas une variable déclarée dans la
  boucle. L'interpréteur la verrait au tour suivant ;
- une fonction qui lit un nom défini nulle part s'arrête, comme dans
  l'interpréteur, sur « Variable 'x' inconnue. ». Mais l'interpréteur
  suggère le nom le plus proche parmi toutes les variables visibles,
  celles des fonctions appelantes comprises : si elles pouvaient changer
  la suggestion, le compilateur refuse le programme.

## Comment ça marche

```
programme.fari
   │  parser (le même que l'interpréteur) + typage (src/typage.rs)
   ▼
AST annoté ── analyse (src/compilateur/analyse.rs) : sous-ensemble, portées
   │  abaissement (src/compilateur/abaisser.rs)
   ▼
IR de Fari (crates/fari-ir) ── vérifiée
   │  générateur de code (crates/fari-gen-cranelift, Cranelift)
   ▼
fichier objet ELF (Linux x86-64 ou ARM64), COFF (Windows) ou Mach-O (macOS)
   │  éditeur de liens de Fari (src/compilateur/lieur.rs ; lieur_pe.rs pour
   │  Windows, lieur_macho.rs pour macOS)
   ▼
socle (runtime fari-runtime en exécutable statique) + code du programme
   = exécutable autonome
```

- **La runtime** (`crates/fari-runtime`) est petite et séparée de
  l'interpréteur : environ 4 500 lignes, et pour seules dépendances
  `num-bigint`, `num-integer`, `num-traits` (entiers sans limite),
  `num-complex` (savoir, comme l'interpréteur, si un résultat serait
  complexe), `libm` (les fonctions réelles de musl, en Rust, par `fari-commun`),
  `indexmap` (la table ordonnée des dictionnaires, celle de
  l'interpréteur) et `fari-commun`, les calculs qu'elle partage avec
  l'interpréteur (le tri, les bornes des tranches, les méthodes, les
  découpages et remplacements de textes, les encodages, les suggestions
  « Vouliez-vous dire… ? »). Elle donne au code
  compilé les valeurs dynamiques (comptées par références), les listes et
  les dictionnaires, l'affichage, les opérations entre valeurs de types
  variés et les messages d'erreur.
- **Le contrat** entre le code compilé et la runtime (`crates/fari-abi`)
  fixe la représentation des valeurs (deux mots : étiquette et contenu) et
  une table de services appelés par le code. Tous les paramètres des
  services sont des mots de 64 bits ; une valeur rendue est écrite à une
  adresse reçue en premier paramètre, car les systèmes ne rendent pas une
  structure de 16 octets de la même façon (registres sous Linux, adresse
  cachée sous Windows). Une fonction employée comme valeur a une **porte
  d'entrée** produite par le compilateur : la runtime l'appelle (appel
  d'une valeur, `filtrer`, `trier_par`…) avec les arguments, et la porte
  les vérifie comme l'interpréteur avant d'appeler la fonction compilée.
- **Le socle** est la runtime compilée une fois pour toutes en exécutable
  statique (musl sous Linux ; sous Windows, un `.exe` qui n'a besoin que
  des DLL du système ; sous macOS, lié à la seule bibliothèque du système),
  avec une place réservée (section `.fari_socle`, `__DATA,__fari_socle`
  sous macOS) pour l'adresse du programme. `fari compiler` y ajoute le code du programme
  dans de nouveaux segments et applique les relocations lui-même :
  pas besoin de compilateur C, de `ld` ni de Rust sur la machine.
- **L'IR** ne connaît pas Cranelift : un autre générateur de code
  (LLVM, ou un générateur maison) peut le remplacer sans toucher à l'IR ni
  au front-end.

### Sans runtime (niveau 4)

Pour Linux (x86-64 et ARM64), un programme **entièrement typé** se compile
sans runtime ni socle : tout le code est généré par Cranelift, plus
quelques instructions écrites à la main (point d'entrée, appel système,
changement de pile, retour de signal), chacune documentée avec sa source en
assembleur dans `src/compilateur/lieur_autonome.rs` et vérifiée au
désassemblage par les tests. L'exécutable n'a aucun fichier précompilé :
fib(27) donne un exécutable de 4 496 octets (x86-64) ou 4 144 octets
(ARM64). Sous Windows x86-64 aussi, sans aucune instruction écrite à la
main (voir [Windows x86-64](#windows-x86-64)).

Ce que ce mode accepte aujourd'hui :

- des fonctions dont les paramètres et le résultat sont `entier`, `reel`,
  `bool`, `texte` ou `liste[T]`, et des procédures (sans `rend`) ; la
  récursion ;
- des variables `entier` annotées ; `reel` et `bool` peuvent être déduits
  de leur valeur (`quet r <- 2.5`). Un entier non annoté est refusé, avec
  ce qu'il faut écrire (`quet n: entier <- …`) : sans annotation, un entier
  est sans limite et demande la runtime ;
- `+ - * / // % **` et la négation entre entiers, avec les mêmes erreurs
  que l'interpréteur (dépassement, division et modulo par zéro, exposant
  négatif) ; les comparaisons, `et`, `ou`, `non` ;
- les réels : `+ - * / %` et la négation, mêlés ou non à des entiers
  (`n + 2.5`, `n / 2`), avec les infinis, NaN, `-0.0`, et les erreurs de
  division et de modulo par zéro ; le reste de `%` est celui de
  l'interpréteur (`fmod` de musl transcrit, puis le signe du diviseur) ;
- `si`, `altresi`, les boucles `de … jusques a … pas …` et `in quant`,
  `cessar`, `avant` ; la variable de `de i: entier <- …` se calcule
  directement, celle de `de i <- …` est un entier sans type (sans
  limite), à copier d'abord dans une variable `entier` ;
- `dist` avec une ou plusieurs valeurs (textes, entiers, réels,
  booléens) ; une écriture par ligne. Les réels s'écrivent avec
  l'algorithme de l'interpréteur (`fari-commun/src/reel.rs`), transcrit
  ligne à ligne en code Cranelift : les tests comparent les deux sur des
  cas limites et 8 000 réels au hasard à chaque lancement (400 000 une
  fois, par le test ignoré `autonome_reels_en_grand`), et le reste de `%`
  sur 4 000 paires ;
- des fonctions qui lisent des variables `entier`, `reel` ou `bool` du
  niveau principal : comme l'interpréteur, la fonction en prend une copie
  à sa définition ; chaque appel repart de cette copie, et ce qu'il y
  change reste à lui. Dans la fonction, un entier copié est sans type
  (sans limite) : il s'écrit, se compare, se range dans un `entier` ou se
  rend, mais un calcul avec lui est refusé, avec ce qu'il faut écrire ;
- les fonctions prédéfinies `abs`, `min`, `max`, `racine`, `signe`,
  `entier`, `reel`, `plancher`, `plafond`, `arrondir` et `troncature`
  (et leurs autres noms : `absolu`, `minimum`, `sqrt`, `floor`, `round`…),
  sur des entiers et des réels, avec les résultats de l'interpréteur (zéros
  signés, infinis, NaN, égalités d'arrondi). Comme dans l'interpréteur,
  leur résultat entier est sans limite : `plancher`, `plafond`, `arrondir`
  et `troncature` d'un réel, et `abs` d'un entier, vont donc dans un
  `entier` (variable annotée, argument, résultat d'une fonction
  `rend entier`), avec l'erreur de l'interpréteur si la valeur n'y tient
  pas (trop grande, infinie ou NaN) ; les autres résultats entiers
  (`signe`, `entier`, `min` et `max` d'entiers…) s'écrivent, se comparent
  ou se rangent dans un `entier`, mais ne se calculent pas directement.
  `arrondir(x, k)` veut un nombre de chiffres `k` écrit en chiffres, `min`
  et `max` des valeurs du même type. La racine d'un négatif s'arrête comme
  avec le socle (voir [Différences voulues](#différences-voulues)). Les
  tests comparent à l'interpréteur des cas limites, les erreurs, et
  600 tours au hasard à chaque lancement (200 réels et 200 entiers par
  programme de 100 tours ; davantage par le test ignoré
  `autonome_predefinies_en_grand`) ;
- les textes : textes écrits, variables (annotées `texte` ou déduites de
  leur valeur), paramètres et résultats `texte`, copies du niveau
  principal ; `+` entre deux textes, `*` d'un texte par un entier (dans
  les deux ordres ; vide pour 0 ou moins), les comparaisons de deux textes
  (dans l'ordre des octets UTF-8, comme l'interpréteur), `longueur` (en
  caractères ; son résultat est un entier sans type, comme celui des
  autres prédéfinies) ; `+` entre un texte et un entier, un réel ou un
  booléen (dans les deux ordres : la valeur écrite comme `dist` l'écrit),
  donc les textes interpolés (`"n = {n}"`, sans mise en forme), et
  `texte(x)` (ou `str`, `chaine`, `en_chaine`) d'un entier, d'un réel,
  d'un booléen ou d'un texte ; l'index d'un texte (`t[i]`, par un entier :
  à partir de 1, négatif depuis la fin), ses tranches (`t[a..b pas p]`,
  bornes entières ou absentes, pas quelconque non nul), `in` et `non in`
  (la valeur de gauche, texte, nombre ou booléen, mise en texte),
  `por cadhuna c in t` (une seule variable) et `t[i] <- x` (`x` texte,
  nombre ou booléen, mis en texte ; aussi `t[i][j] <- x`) ; voir
  [Textes sans runtime](#textes-sans-runtime) ;
- les listes typées `liste[entier]`, `liste[reel]`, `liste[bool]` et
  `liste[texte]` : index, tranches, `+`, `*`, `=`, `in`, `por cadhuna`,
  `ajouter`, `inserer`, `pop`, `vider`, `copier`, `trier` ; voir
  [Listes sans runtime](#listes-sans-runtime) ;
- les dictionnaires typés `dict[texte, V]` (V : `entier`, `reel`, `bool`,
  `texte` ou une liste typée) : `d[k]`, `d[k] <- v`, `in`, `=`,
  `por cadhuna`, `obtenir` avec un défaut, `retirer`, `definir`,
  `mettre_a_jour`, `clefs`, `valeurs`, `copier`, `vider` ; voir
  [Dictionnaires sans runtime](#dictionnaires-sans-runtime) ;
- `lever "texte"`, et une fonction typée qui finit sans rendre ;
- plusieurs fichiers (`querre`), le rapport d'erreur nommant le bon.

Le reste (`//` et `**` avec un réel, un texte mêlé à une valeur sans type
comme `nul`, la valeur de vérité d'un texte, l'index ou les bornes d'une
tranche d'un texte d'un autre type qu'entier, l'affectation d'une tranche
d'un texte, le parcours d'un texte à plusieurs variables, les méthodes des
textes, `entier(t)`, les listes sans type d'éléments et les dictionnaires
sans type rangés dans une variable ou mêlés, les compréhensions, les autres
fonctions prédéfinies comme `sin`, `min` d'entiers et de réels mêlés,
`assaier`…) est refusé avec la ligne et la raison, et le mode automatique
prend alors le socle.

L'exécutable est un PIE statique : pas d'interpréteur (`PT_INTERP`), pas de
table dynamique, donc aucune relocation à faire au démarrage ; aucun
segment à la fois exécutable et modifiable ; pile non exécutable. Il tourne
avec une pile de 256 Mo (réservée, occupée seulement au besoin) et une page
de garde. La pile épuisée donne la sortie déjà écrite, le message de Rust
(`thread 'main' (…) has overflowed its stack`, `fatal runtime error: stack
overflow, aborting`) et l'arrêt par SIGABRT (code 134 dans un shell), comme
l'interpréteur ; la sortie fermée, le code 141 sans rien sur la sortie
d'erreur.

#### Textes sans runtime

Un texte est un bloc `{compte, longueur}` suivi de ses octets UTF-8, comme
dans la runtime ; un texte écrit dans le programme est une constante,
jamais comptée ni libérée. Une variable, un paramètre ou un résultat garde
une référence ; écrire une variable relâche son ancien texte, et la sortie
d'une fonction relâche ceux de ses variables (y compris quand une erreur
la traverse).

- L'allocateur est généré par Cranelift, comme le reste. Un bloc de
  64 Kio au plus (en-tête compris) prend la plus petite classe qui le
  contient (32 octets à 64 Kio) ; libéré, il est gardé pour un prochain
  bloc de la même classe, jamais rendu au système. Une classe vide est
  servie par une réserve de 1 Mio. Un plus grand bloc a ses propres pages,
  rendues dès qu'il est libéré. Les pages viennent de `mmap` et `munmap`
  sous Linux, de `VirtualAlloc` et `VirtualFree` sous Windows : ces deux
  importations ne sont là que si le programme a des textes.
- Mémoire épuisée : le message de Rust (`memory allocation of N bytes
  failed`, puis la note sur `RUST_BACKTRACE`) sur la sortie d'erreur,
  puis l'arrêt du socle (SIGABRT sous Linux, code 134 dans un shell). N
  est la longueur du texte demandé : `"ab" * n` avec n = 10¹⁵ donne
  exactement la sortie de l'interpréteur et du socle. Un épuisement
  progressif peut s'arrêter à une autre opération qu'avec le socle (les
  deux allocateurs diffèrent), avec le même message.
- Un entier, un réel ou un booléen mis en texte (`t + n`, `"{r}"`,
  `texte(b)`) s'écrit comme `dist` l'écrit, par les mêmes fonctions : les
  chiffres vont dans une zone de la pile, puis dans un texte neuf de la
  taille exacte. Un booléen devient l'une des deux constantes « vrai » et
  « faux », sans rien allouer ; un entier écrit en chiffres, un texte
  constant. Ces fonctions et ces constantes ne sont dans l'exécutable que
  si le programme en a besoin.
- L'index, les tranches, `in`, les parcours et les remplacements d'un
  caractère suivent l'interpréteur : mêmes positions (les tranches par les
  règles de `fari_commun::tranche`, communes avec l'interpréteur), mêmes
  messages (« Index N hors bornes. », « Index N hors bornes (longueur
  L). », « Tranche: le pas ne peut pas être zéro. »). Un texte n'est
  jamais changé en place : `t[i] <- x` fait un texte neuf, réaffecté à la
  cible, et ses copies (une autre variable, un argument, la copie du
  niveau principal dans une fonction) ne changent pas. `por cadhuna`
  retient le texte pris au départ pendant tout le parcours : le corps peut
  changer la variable sans changer les tours.
- Les positions se comptent en caractères en parcourant les octets :
  `t[i]` coûte le chemin jusqu'au caractère i (depuis le début, ou depuis
  la fin pour un index négatif) ; `t[i] <- x`, ce chemin et la copie du
  texte ; une tranche, un passage sur le texte (deux pour un pas autre
  que 1) ; `por cadhuna`, un seul passage en tout. `in` cherche par
  l'algorithme « Two-Way » de Crochemore et Perrin, celui de la
  bibliothèque de Rust (`TwoWaySearcher`, transcrit) : au plus 2n
  comparaisons d'octets quel que soit le motif, sans mémoire de plus ; un
  octet au bout de la fenêtre qui n'est pas dans le motif (par ses 6 bits
  de poids faible) la fait sauter tout entière. Ces fonctions ne sont dans
  l'exécutable que si le programme en a besoin. Mesuré sous Linux x86-64
  (meilleur de trois lancements) sur « é日a😀 » répété, de 1 à 4 octets
  par caractère : `por cadhuna` parcourt 250 002 caractères en 8 ms,
  1 000 002 en 30 ms et 2 000 001 en 61 ms (le socle : 50, 197 et
  398 ms, avec un pic de 13 à 100 Mo ; l'interpréteur, construit en mode
  release mais sans LTO : 161,
  614 et 1 247 ms). Deux recherches d'un motif de 1 001 octets presque
  présent partout (« a » répété puis « b », présent à la fin, puis
  absent) prennent environ 0,07 s dans un texte de 10 000 001 octets ;
  dans un texte courant (« Hé, ça va ? » répété, 9 600 003 octets), où le
  bout de la fenêtre est souvent absent du motif, 0,03 s. Des motifs
  défavorables restent linéaires : 100 001 octets presque présents partout
  dans un texte d'un million, des motifs périodiques qui échouent à leur
  fin. Une boucle sur `t[i]` est quadratique, et `in` plus lent que dans
  le socle : voir [Limites actuelles](#limites-actuelles).
- Une répétition d'une taille impossible (au-delà d'un mot, ou de
  `isize::MAX` octets) donne la panique de Rust (`capacity overflow`), à
  l'emplacement de la bibliothèque de Rust que l'interpréteur donnerait
  (relevé par `fari compiler` dans sa propre bibliothèque), puis le même
  arrêt que le socle.
- Sous Windows, ces arrêts finissent avec le code `0xC0000409` (celui de
  l'arrêt d'un programme Rust), comme le socle : vérifié sur le vrai
  Windows par la CI (run 51857110803), où les trois cas (mémoire épuisée
  et deux tailles impossibles) donnent, sans runtime et avec le socle, le
  même message au numéro du fil près et ce même code. Sous Wine, les deux
  finissent avec 9.
- Les tests comparent à l'interpréteur et au socle un programme qui
  emploie chaque opération et ses cas limites (vide, répétitions nulles ou
  négatives, accents et emoji, textes de 180 000 octets, récursion, valeurs
  par défaut, copies du niveau principal), les erreurs au milieu des
  calculs de textes, et des programmes au hasard ; chacun est aussi
  vérifié instrumenté (voir plus bas). Un programme de charge crée et lâche
  200 000 petits textes et 300 textes de 1 Mo, et fait grandir un texte
  jusqu'à 40 000 octets : sous Linux x86-64, il tourne dans 64 Mo d'espace
  d'adresses. Sur le vrai Windows (run 51857110803), lancé dans un
  « job » qui plafonne sa mémoire engagée à 64 Mo, il donne la sortie de
  l'interpréteur avec un pic de 3,4 Mo (le socle : 6,3 Mo). Les
  37 programmes de textes des tests (dont leurs versions instrumentées)
  y donnent la sortie, les erreurs et le code de l'interpréteur.
- Les mises en texte ont leurs propres tests, eux aussi comparés à
  l'interpréteur et au socle et vérifiés instrumentés : un programme qui
  emploie chaque forme (entiers extrêmes, zéros signés, infinis, NaN,
  réels de plus de 300 chiffres, entiers sans type, accolades doublées,
  plus de 64 morceaux interpolés, fonctions et récursion), les erreurs au
  milieu des mises en texte, et des programmes au hasard. Leur programme
  de charge met 200 000 fois des nombres et des booléens en texte, écrit
  100 000 fois deux réels (jusqu'à 300 chiffres), et fait grandir un
  texte par interpolation jusqu'à 20 000 octets : sous Linux x86-64, il
  tourne dans 64 Mo d'espace d'adresses, en 0,46 s avec un pic de
  0,15 Mo (le socle : 1,57 s, 0,7 Mo). Sur le vrai Windows (run
  51866845840), sous le même plafond de 64 Mo, il donne la sortie de
  l'interpréteur en 237 ms avec un pic de 1,5 Mo (le socle : 513 ms,
  4,7 Mo) ; les programmes des mises en texte (et leurs versions
  instrumentées et socle) y sont tous conformes.
- L'index, les tranches, `in`, les parcours et les remplacements ont leurs
  tests (`tests/compilation/autonome/caracteres.rs`), comparés à
  l'interpréteur et au socle et vérifiés instrumentés : un programme de
  chaque opération et de ses cas limites (caractères de 1 à 4 octets,
  index négatifs et extrêmes, bornes hors du texte ou croisées, pas
  extrêmes (2⁶³ − 1 et −2⁶³), texte vide, texte changé pendant son
  parcours, `rendre` dans un parcours), les textes partagés (`t[i] <- x` sur une copie, un argument,
  la copie du niveau principal dans une fonction, un texte qu'on
  parcourt), les erreurs (dont au milieu d'un parcours) et des programmes
  au hasard ; pour `in`, ses cas limites (motif vide, plus long que le
  texte, correspondances partielles répétées, caractères qui ne diffèrent
  que par un octet), 8 000 recherches au hasard sur deux alphabets
  (2 000 sous qemu et Wine), et des motifs défavorables qui doivent finir
  en moins d'une minute dans 64 Mo d'espace d'adresses. Leur programme de
  charge parcourt un texte de 200 000 caractères (500 000 octets), fait
  100 000 fois un index, une tranche, un `in` et un remplacement sur des
  textes neufs, change 3 000 caractères d'un texte de 9 000, et cherche
  un motif de 1 001 octets dans un texte de 100 001 : sous Linux x86-64,
  il tourne dans 64 Mo d'espace d'adresses, en 0,13 s avec un pic de
  0,6 Mo (le socle : 1,00 s, 10,4 Mo ; l'interpréteur, construit sans
  LTO : 0,85 s, 25,9 Mo). Sur le vrai Windows (run 51882057451), sous le plafond de
  64 Mo, il donne la sortie de l'interpréteur en 143 ms avec un pic de
  2,1 Mo (le socle : 382 ms, 11,6 Mo) ; les programmes des caractères et
  des textes partagés (et leurs versions instrumentées et socle) y sont
  tous conformes.

##### Mode instrumenté (tests seulement)

La variable d'environnement `FARI_INSTRUMENTE`, réservée aux tests, fait
produire à `fari compiler` un programme sans runtime qui vérifie ses
blocs (textes, listes et dictionnaires) :

- `1` : un bloc libéré est empoisonné, effacé et jamais réutilisé ; le
  retenir ou le relâcher ensuite est une double libération (« fari
  (instrumenté) : double libération d'un bloc. », code 99). À la fin du
  programme, après les copies du niveau principal, un bloc encore vivant
  est une fuite (« fari (instrumenté) : fuite de mémoire : N bloc(s)
  jamais libéré(s), M octet(s). », code 98).
- `fuite` et `double` : les mêmes vérifications, avec une faute voulue
  (aucun bloc n'est jamais libéré ; retenir ne compte rien), pour
  vérifier qu'elles sont vues.
- `collisions` : les vérifications de `1`, et toutes les clés des
  dictionnaires ont la même empreinte : elles se heurtent toutes dans la
  table de hachage, et le programme doit faire exactement de même.
- Vide, elle compte comme absente ; toute autre valeur est refusée
  (code 2).

La ligne du mode le signale : « fari compiler : mode autonome (niveau 4,
sans runtime), instrumenté (FARI_INSTRUMENTE=1, pour les tests) ». Avec le
socle, la variable est sans effet, et la ligne du mode le dit aussi. Un
programme instrumenté garde tous ses blocs libérés : il n'est pas fait
pour un long calcul.

#### Listes sans runtime

Les listes typées `liste[entier]`, `liste[reel]`, `liste[bool]` et
`liste[texte]` se compilent sans runtime : variables annotées, paramètres,
résultats (`rend liste[texte]`), valeurs par défaut, copies du niveau
principal dans une fonction.

- Opérations : listes écrites (`[1, 2]`, `[]`), `l[i]` (à partir de 1,
  négatif depuis la fin), `l[i] <- x`, `longueur`, tranches
  `l[a..b pas p]`, `+` entre deux listes, `l * n`, `=` et `!=`, `in` et
  `non in`, la liste mise en texte comme l'écrit l'interpréteur (`dist`,
  `texte(l)`, `"…" + l`, `l in "…"`), `por cadhuna x in l` (une seule
  variable), et les méthodes `ajouter`, `inserer`, `pop` (sans argument ou
  avec une place), `vider`, `copier` et `trier` (et leurs autres noms
  `append`, `insert`, `depiler`, `clear`, `copy`, `sort`), avec le nombre
  exact d'arguments ; `trier(l)`, qui rend une liste neuve (voir
  [Tri](#tri)).
  Mêmes positions et mêmes messages que l'interpréteur (« Index N hors
  bornes. », « Index N hors bornes (longueur L). », « pop(): liste
  vide. », « pop(): indice N hors limites (liste de L élément(s)). »,
  « Tranche: le pas ne peut pas être zéro. », « Opération '+' invalide
  entre liste[entier] et liste[reel] »).
- Typage, selon les règles des listes typées : une liste écrite à un
  endroit annoté y naît typée, et chaque élément est vérifié à la
  compilation. Un élément d'un autre type (`l.ajouter(1.5)` dans une
  `liste[entier]`) est refusé, puisque l'interpréteur le refuserait au
  lancement. Une liste sans type d'éléments (écrite hors d'un endroit
  annoté) n'est acceptée qu'employée sur-le-champ (`dist([1, 2])`,
  `l + [3]`, `por cadhuna x in [1, 2]`) ; rangée dans une variable
  (`quet m <- [1, 2]`), elle est refusée : dans l'interpréteur, elle
  accepterait ensuite n'importe quel élément. Une copie d'une liste typée
  (`quet m <- l`) est acceptée.
- Partage, comme l'interpréteur : `m <- l` et le passage en argument
  désignent la même liste ; `p <- …` dans une fonction ne change que
  `p` ; une fonction voit la liste du niveau principal telle qu'elle était
  à sa définition, et la change ; `+`, les tranches, `copier()` et `*` font
  des listes neuves ; `por cadhuna` prend les éléments au départ (la liste
  peut changer pendant le parcours sans changer les tours) ; `=` compare
  les valeurs (`[1, 2] = [1.0, 2.0]` est vrai).
- Comme dans l'interpréteur, un élément d'une `liste[entier]` (`l[i]`,
  `l.pop()`, la variable d'un parcours) est un entier sans type (sans
  limite) : il s'écrit, se compare, se range dans un `entier`, mais un
  calcul direct avec lui est refusé. Le message donne la variable typée à
  écrire, avec le code du programme (`quet n: entier <- l[i]`, puis
  `l[i] <- n + 1`).
- Une liste est un bloc de 16 octets de l'allocateur des textes (compte,
  longueur, adresse des éléments) ; ses éléments sont dans un second bloc,
  8 octets chacun, remplacé par un bloc deux fois plus grand quand il est
  plein. L'adresse de la liste ne change jamais. Une liste de textes
  possède ses textes : ils sont relâchés quand la liste meurt, qu'un
  élément est remplacé ou retiré, ou que la liste est vidée, y compris
  quand une erreur arrête le programme. `ajouter` et `pop()` coûtent un
  temps constant (amorti) ; `inserer` et `pop(i)` déplacent les éléments
  qui suivent ; `in` et `=` parcourent les éléments.
- Mémoire épuisée par une liste trop grande (`l * n`) : le message de Rust
  (`memory allocation of N bytes failed`, puis la note sur
  `RUST_BACKTRACE`) et l'arrêt par SIGABRT, comme le socle et
  l'interpréteur. N diffère : l'interpréteur et le socle font grandir leur
  liste, le niveau 4 demande la taille entière d'un coup (ou la plus
  grande possible si elle dépasse). Vérifié sous Linux x86-64 seulement.
- Refusés pour l'instant, avec la ligne et la raison (le mode automatique
  prend alors le socle) : les listes sans annotation `liste[T]`, mêlées ou
  contenant `nul`, les autres méthodes (`inverser`,
  `joindre`…), `<` et `>` entre listes, l'affectation d'une tranche, les
  compréhensions, `n * l` (écrire `l * n`), la valeur de vérité d'une
  liste (écrire `longueur(l) > 0`), les autres fonctions prédéfinies sur
  une liste (`somme`…), et `assaier`.
- Les tests (`tests/compilation/autonome/listes.rs`) comparent à
  l'interpréteur et au socle, et vérifient instrumentés : un programme de
  chaque opération sur les quatre types d'éléments ; des cas limites
  (liste écrite par `dist` après l'évaluation de toutes ses valeurs,
  `t[i][j] <- x` dans une liste de textes, réels particuliers, listes
  vides, fonctions qui rendent une liste, liste qui grandit par les deux
  bouts) ; les cinq règles de partage ; une liste changée pendant son
  parcours (ajout, `vider`, réaffectation, `pop`, `avant`, `cessar`,
  parcours imbriqués de la même liste, `rendre` au milieu) ; le comptage
  des références (élément remis à sa place ou copié dans la même liste,
  valeur par défaut changée, liste rendue telle quelle, valeurs jetées,
  récursion) ; des listes à travers un module ; 24 erreurs au milieu de
  textes rangés dans des listes, dont dans une fonction, dans un parcours
  et pendant que des listes temporaires sont vivantes ; une modification
  refusée (sans runtime, le message donne la longueur restée intacte ;
  avec `assaier`, le socle montre la liste inchangée, comme
  l'interpréteur) ; 41 refus. Tous passent sous Linux x86-64, ARM64
  (qemu) et Wine (sauf la mémoire épuisée et le plafond de 64 Mo, sous
  Linux natif seulement). Le programme de charge fait un million
  d'`ajouter`, puis crée et lâche 100 000 petites listes d'entiers et
  100 000 de textes : sous Linux x86-64, il tourne dans 64 Mo d'espace
  d'adresses ; le même programme, plus court, est vérifié instrumenté.
- Mesuré sous Linux x86-64 (meilleur de 3 à 5 lancements ; pic de mémoire
  lu dans `VmHWM` à la sortie du programme) : le programme de charge prend
  0,035 s avec un pic de 8,1 Mo (le socle : 0,148 s, 15,9 Mo) ; un
  programme mêlé (crible de 2 millions de booléens, un million d'`ajouter`
  puis de `pop()`, 200 000 textes et un `in`, 300 000 `inserer` à la fin,
  une tranche avec pas parcourue), 0,149 s et 34,6 Mo (le socle : 1,172 s,
  63,5 Mo). Opération par opération, le niveau 4 est de 1,4 à 7 fois plus
  rapide que le socle : 3 millions de `l[i]` en 0,038 s (0,076 s),
  30 000 `inserer` en tête en 0,66 s (3,15 s), 300 `in` absents dans
  100 000 entiers en 0,038 s (0,261 s), 30 égalités de deux listes d'un
  million en 0,092 s (0,409 s), 30 tranches `l[.. pas 2]` d'un million en
  0,181 s (0,866 s), 30 000 `pop(1)` en 0,349 s (0,581 s), 30 `copier()`
  d'un million en 0,554 s (0,774 s), 200 000 réels et 200 000 textes mis
  en texte en 0,090 s (0,317 s). Le pic est environ deux fois plus petit
  qu'avec le socle quand les listes sont grandes.
- Tailles : un programme qui affiche une `liste[entier]` fait 6 736 octets
  (x86-64), une liste de textes avec `ajouter` 7 504 ; le programme des
  tests qui emploie chaque opération, 35 424 octets (25 792 pour ARM64,
  35 840 pour Windows), contre 931 904 avec le socle ; le programme de
  charge, 9 120 (8 032, 9 728), contre 861 592.

##### Listes de listes

Les listes de listes typées (`liste[liste[entier]]`,
`liste[liste[liste[texte]]]`…, jusqu'à 63 niveaux) se compilent aussi sans
runtime, avec les règles et les messages de l'interpréteur (voir
[`Fari.md`](Fari.md)).

- Opérations : celles des listes, à chaque niveau (`m[i][j]`,
  `m[i][j] <- x`, `m[i] <- ligne`, `m.ajouter([1, 2])`, `inserer`, `pop`,
  `vider`, `copier`, `trier`, tranches, `+`, `*`, `=`, `!=`, `in` d'une ligne,
  mise en texte, `por cadhuna ligne in m`), en variables, paramètres,
  résultats, valeurs par défaut (neuves à chaque appel) et copies du
  niveau principal ; et `copie_profonde(m)` (pour toute liste typée).
- Naissance, comme l'interpréteur : à une place typée, une liste neuve
  naît typée à chaque niveau où elle est neuve (un littéral et ses lignes
  littérales, `+` et `*` de telles listes, `copie_profonde`) ; une ligne
  qui entre dans une matrice typée naît du type des lignes
  (`m.ajouter([3])`, `m.inserer(1, [])`, `m[i] <- [7, 8]`, `m + [[10]]`,
  `[[]] + m`). Chaque élément est vérifié à la compilation.
- Partage, comme l'interpréteur : une ligne est une liste, partagée et non
  copiée. `[[0] * 2] * 2` répète la même ligne ; `m[i]`, `m.pop()`, la
  variable d'un parcours, `+`, les tranches, `copier()` et `*` gardent les
  mêmes lignes ; `copie_profonde` copie chaque ligne (une ligne partagée,
  à chaque place où elle est). Une liste typée ne peut pas se contenir
  (son type l'interdit) : le comptage des références suffit.
- Une matrice garde l'adresse de chaque ligne (8 octets) et une
  référence sur elle ; libérer la matrice relâche ses lignes, y compris
  quand une erreur arrête le programme. `=` et `in` comparent les valeurs
  à toutes les profondeurs (`[[1]] = [[1.0]]` est vrai) ; la mise en
  texte écrit chaque ligne une fois, puis assemble le tout en une seule
  allocation.
- Refusés, avec la ligne et la raison (le mode automatique prend alors le
  socle) : à une place typée, une liste de listes dont seul le premier
  niveau est neuf (une tranche, `copier()` ou `trier` d'une liste sans type :
  `[[1], [2]][1..2]`) ou une ligne prise dans une liste sans type
  (`[[1], [2]][1]`), que l'interpréteur refuse au lancement
  (`copie_profonde(…)` est la façon de faire) ; une liste de listes sans
  type rangée dans une variable ou parcourue ; un littéral qui mêle des
  lignes de types différents (`[[1], [1.5]]`) ; comme au premier niveau,
  les compréhensions et les méthodes autres que celles ci-dessus
  (`inverser`…).
- Les tests (`tests/compilation/autonome/listes_imbriquees.rs`, et les
  `listes_imbriquees_*` de `tests/compilation.rs`) comparent à
  l'interpréteur et au socle, et vérifient instrumentés : un programme de
  matrices de chaque type de base, sur deux et trois niveaux (chaque
  opération, lignes partagées, copies profondes, égalité et `in` entre
  profondeurs et types, matrice changée pendant son parcours, fonctions,
  valeurs par défaut) ; des cas limites (ligne remise à sa place ou
  rendue par une fonction, cinq niveaux, matrice du niveau principal
  changée par une fonction, `cessar` et `rendre` au milieu d'un parcours,
  `[[]]` devant une matrice de textes) ; 15 erreurs pendant que des matrices de textes
  neufs sont vivantes (dans une fonction, un parcours, une copie) ;
  9 refus, avec le socle qui fait alors comme l'interpréteur ; une
  matrice venue d'un module ; une fuite et une double libération
  injectées, que le mode instrumenté voit. Le programme de charge
  construit une matrice de 300 × 300, multiplie un coin de 40 × 40 par
  l'identité, puis crée et lâche 50 000 petites matrices (plus de 64 Mo en
  tout) : sous Linux x86-64, il tourne dans 64 Mo d'espace d'adresses ;
  le même programme, plus court, est vérifié instrumenté.
- Mesuré sous Linux x86-64 contre le même programme compilé avec le
  socle (meilleur de 5 lancements ; pic de mémoire lu dans `VmHWM` à la
  sortie du programme) : le produit de deux matrices de 200 × 200
  (8 millions de `a[i][k]` et de `b[k][j]`) prend 0,130 s avec un pic de
  1,2 Mo (le socle : 0,719 s, 2,4 Mo) ; 300 000 petites matrices de textes
  et d'entiers créées, copiées en profondeur et lâchées, 0,148 s
  (0,947 s) ; une matrice de 1 000 × 1 000 copiée en profondeur et
  comparée 10 fois, puis 100 `in` d'une ligne absente, 0,070 s et
  23,6 Mo (0,456 s, 49,9 Mo) ; 2 000 × 100 réels et 50 000 lignes de
  textes mis en texte, 0,066 s (0,201 s) ; le programme de charge des
  tests, 0,098 s et 2,0 Mo (0,518 s, 3,5 Mo). Soit de 3 à 6,5 fois plus
  vite qu'avec le socle.
- Tailles : le programme des matrices des tests fait 55 328 octets
  (39 728 pour ARM64, 51 200 pour Windows), contre 971 440 avec le
  socle ; le programme de charge, 19 344 (15 872, 18 944), contre
  881 552.

##### Tri

`trier(l)` (ou `sort(l)`) rend une liste neuve, triée ; `l.trier()` (ou
`l.sort()`) trie la liste sur place et ne rend rien. Les deux se compilent
sans runtime pour toutes les listes typées, listes de listes comprises, et
pour les listes écrites sur-le-champ (`dist(trier([2, 1]))`).

- Même ordre que l'interpréteur, celui de `<` : les nombres, `faux` avant
  `vrai`, les textes par points de code (`"Z"` avant `"a"`, `"é"` après
  `"z"`), les lignes élément par élément puis la plus courte d'abord. Le
  tri est stable : des éléments égaux (`0.0` et `-0.0`, deux lignes de
  mêmes valeurs) gardent leur ordre. C'est le tri par fusion de
  l'interpréteur, avec les mêmes comparaisons dans le même ordre : une
  liste de réels qui contient `NaN` (ni inférieur ni supérieur à rien)
  donne donc le même résultat que lui.
- Naissance, comme l'interpréteur : `trier(l)` est sans type, et naît typée
  à une place typée (`quet s: liste[entier] <- trier(l)`,
  `m.ajouter(trier(l))`, `l + trier(l)`). `trier(m)` d'une liste de listes
  typée garde les mêmes lignes, partagées et déjà typées
  (`quet r: liste[entier] <- trier(m)[1]` est accepté) ; `trier([[2], [1]])`
  garde des lignes sans type, refusées à une place typée :
  `copie_profonde(trier([[2], [1]]))` est la façon de faire.
- Un tri ne peut pas échouer : tous les éléments sont du même type. Il
  demande un bloc de travail de la moitié de la liste, rendu aussitôt.
- Refusés, avec la ligne et la raison (le mode automatique prend alors le
  socle, qui donne les résultats et les messages de l'interpréteur) :
  `trier(l, f)` et tout autre nombre d'arguments, `trier_par`, une valeur
  qui n'est pas une liste (« trier(): liste requise. » au lancement), une
  liste mêlée, même d'entiers et de réels, la valeur de `l.trier()`, et
  `quet u <- trier(l)` sans annotation.
- Les tests (`tests/compilation/autonome/trier.rs`) comparent à
  l'interpréteur et au socle, et vérifient instrumentés : un programme des
  quatre types d'éléments ; un programme de listes de listes à deux et
  trois niveaux (lignes partagées, égales, naissances) ; des listes avec
  `NaN`, infinis et zéros signés ; 5 erreurs pendant que des listes triées
  sont vivantes ; une fonction du programme nommée `trier` ; 17 refus, avec
  le socle qui fait alors comme l'interpréteur ; deux programmes au hasard
  (chaque longueur de 0 à 33, sur les quatre types, et des listes de
  listes) ; une charge (200 000 entiers, 50 000 textes, 30 000 petites
  matrices) qui, sous Linux x86-64, tourne dans 64 Mo d'espace d'adresses.
  Tous passent sous Linux x86-64, ARM64 (qemu) et Wine.
- Mesuré sous Linux x86-64 contre le même programme compilé avec le socle
  (meilleur de 7 lancements, construction de la liste comprise) : un
  million d'entiers triés, puis triés deux fois sur place, 0,329 s avec un
  pic de 19,1 Mo (3,763 s, 61,8 Mo) ; 500 000 réels triés deux fois,
  0,173 s (1,241 s) ; 200 000 textes triés deux fois, 0,245 s (0,844 s) ;
  200 000 lignes de deux entiers triées deux fois, 0,220 s (2,052 s) ;
  300 000 listes de cinq entiers, 0,038 s (0,747 s). Soit de 3 à 20 fois
  plus vite.
- Tailles : trier ajoute 432 octets au programme qui affiche une
  `liste[entier]` ; un programme qui ne trie pas ne change pas.

#### Dictionnaires sans runtime

Les dictionnaires typés `dict[texte, V]` (V : `entier`, `reel`, `bool`,
`texte` ou une liste typée, listes de listes comprises) se compilent sans
runtime : variables annotées, paramètres, résultats
(`rend dict[texte, entier]`), valeurs par défaut, copies du niveau
principal dans une fonction, modules. `exemples/tris.fari`, une fois
annoté, se compile ainsi et donne la même sortie que l'interpréteur.

- Opérations : dictionnaires écrits (`{"a": 1}`, `{}`), `d[k]`,
  `d[k] <- v`, `d[k][i] <- v` (valeurs listes), `longueur`, `in` et
  `non in`, `=` et `!=` (l'ordre des clés ne compte pas), le dictionnaire
  mis en texte comme l'écrit l'interpréteur, `copie_profonde`,
  `por cadhuna k in d`, `por cadhuna k, v in d` (ou `in d.items()`), et les
  méthodes `obtenir(k, défaut)`, `definir`, `retirer`, `mettre_a_jour`,
  `contient`, `clefs`, `valeurs`, `longueur`, `copier`, `vider` (et leurs
  autres noms `get`, `set`, `supprimer`, `update`, `a_clef`, `a_cle`,
  `contains`, `cles`, `keys`, `values`, `len`…).
- Ordre des clés, comme l'interpréteur : celui des ajouts. Une clé remise
  garde sa place ; retirée puis remise, elle va à la fin. `por cadhuna`
  suit les clés et les valeurs du départ, même si le corps en ajoute, en
  retire, vide le dictionnaire ou réaffecte la variable.
- Une clé absente arrête le programme avec le message et la ligne de
  l'interpréteur (« Clé 'x' introuvable. »).
- Typage, selon les règles des dictionnaires typés (voir
  [`Fari.md`](Fari.md)) : un dictionnaire écrit à un endroit annoté y naît
  typé. Les lectures (`d[1]`, `in`, `obtenir`) et les retraits mettent la
  clé en texte ; à l'écriture, une clé qui n'est pas un texte, ou une
  valeur d'un autre type, est refusée à la compilation, puisque
  l'interpréteur la refuserait au lancement. Un dictionnaire sans type
  n'est accepté qu'employé sur-le-champ (`dist({"a": 1})`,
  `d.mettre_a_jour({"b": 2})`).
- Comme pour les listes, une valeur d'un `dict[texte, entier]` est un
  entier sans type (sans limite) : elle s'écrit, se compare, se range dans
  un `entier`, mais un calcul direct (`d[k] + 1`, `d[k] +<- 1`) est refusé.
  Le message donne la variable typée à écrire, avec le code du programme
  (`quet n: entier <- d[k]`, puis `d[k] <- n + 1`).
- Un dictionnaire est un bloc de 40 octets de l'allocateur des textes ;
  ses entrées (empreinte, clé, valeur : 24 octets), dans l'ordre des
  ajouts, et sa table de hachage sont dans un second bloc. Quand il est
  plein, les clés vivantes passent dans un bloc neuf, plus grand, ou de
  même taille si beaucoup ont été retirées : la place des clés retirées
  est reprise. Lire, écrire et retirer coûtent un temps constant (amorti) ;
  l'interpréteur, lui, déplace à chaque retrait les clés qui suivent.
- L'empreinte d'une clé (64 bits) est toujours la même d'un lancement à
  l'autre : un programme sans runtime ne lit rien de l'extérieur, personne
  ne peut donc lui donner des clés choisies pour se heurter. Deux clés de
  même empreinte sont distinguées par leurs octets.
- Mémoire épuisée par un dictionnaire qui grandit sans fin : le message de
  Rust et l'arrêt par SIGABRT, comme le socle (la taille dite diffère).
  Vérifié sous Linux x86-64 seulement.
- Refusés pour l'instant, avec la ligne et la raison (le mode automatique
  prend alors le socle, avec les messages de l'interpréteur) : un
  dictionnaire sans type rangé dans une variable ou mêlé, un dictionnaire
  dans un autre ou dans une liste, `obtenir` sans défaut ou avec un défaut
  d'un autre type, la valeur de `retirer`, `items()` hors d'un parcours à
  deux variables, `+` et `<` entre dictionnaires, la valeur de vérité
  (écrire `longueur(d) > 0`), les tranches, les compréhensions, et les
  autres fonctions prédéfinies sur un dictionnaire.
- Les tests (`tests/compilation/autonome/dicts.rs`) comparent à
  l'interpréteur et au socle, et vérifient instrumentés, puis avec toutes
  les clés en collision : un programme de chaque opération sur les quatre
  types de valeurs simples ; l'ordre, dont les clés retirées puis remises
  et les dictionnaires changés pendant leur parcours ; une clé qui est une
  liste changée par le reste de l'expression (`d.obtenir(l, l.pop())`) ;
  `NaN`, zéros signés et entiers extrêmes ; des listes comme valeurs
  (partage, copies) ; des fonctions ; 20 clés de même empreinte (64 bits)
  ajoutées, retirées et remises ; des milliers de clés (agrandissements,
  tassements) ; trois programmes au hasard ; 13 erreurs pendant que des
  dictionnaires sont vivants ; `exemples/tris.fari` annoté. S'y ajoutent un
  module, 52 refus, la mémoire épuisée et une charge (200 000 clés, 200 000
  clés remplacées, 30 000 petits dictionnaires) qui, sous Linux x86-64,
  tourne dans 64 Mo d'espace d'adresses. Tous passent sous Linux x86-64,
  ARM64 (qemu) et Wine (sauf la mémoire épuisée et le plafond de 64 Mo,
  sous Linux natif seulement).
- Mesuré sous Linux x86-64 contre le même programme compilé avec le socle
  (meilleur de 7 lancements) : un million de comptages sur 1 000 mots,
  0,094 s (0,698 s) ; 300 000 clés ajoutées puis relues, 0,152 s avec un
  pic de 26,2 Mo (0,478 s, 24,1 Mo) ; 2 000 parcours de 1 000 clés,
  0,027 s (1,352 s) ; 500 000 textes rangés sous 500 clés, 0,075 s
  (0,504 s) ; 500 000 `d[k].ajouter(i)`, 0,065 s (0,306 s) ; 300 000 petits
  dictionnaires, 0,028 s (0,339 s) ; 500 000 ajouts et retraits, 0,162 s
  (0,620 s). Soit de 3 à 50 fois plus vite.
- Tailles : un programme qui crée, change et affiche un
  `dict[texte, entier]` fait 9 152 octets (Linux ARM64 : 8 256, Windows :
  10 240) ; `exemples/tris.fari` annoté, environ 24 Ko (le socle :
  890 Ko). Un programme sans dictionnaire ne change pas.

#### Windows x86-64

`fari compiler --cible windows-x86_64` choisit le niveau 4 comme sous
Linux, pour les mêmes programmes, avec le même repli sur le socle et la
même ligne de mode ; `--autonome` l'exige.

- Tout le code est généré par Cranelift, sans aucune instruction écrite à
  la main ; `src/compilateur/lieur_autonome_pe.rs` en fait un exécutable
  PE32+ x86-64 de console. fib(27) : 5 632 octets (avec le socle : environ
  630 Ko).
- Il n'importe que `KERNEL32.dll`, et seulement ces dix fonctions :
  `AddVectoredExceptionHandler`, `ExitProcess`, `GetConsoleMode`,
  `GetCurrentThreadId`, `GetLastError`, `GetStdHandle`,
  `MultiByteToWideChar`, `SetThreadStackGuarantee`, `WriteConsoleW`,
  `WriteFile` ; avec des textes, aussi `VirtualAlloc` et `VirtualFree`.
  L'éditeur de liens refuse toute autre importation.
- Comme le socle : adresse de chargement au hasard (ASLR, `DYNAMIC_BASE`
  et `HIGH_ENTROPY_VA`), données non exécutables (`NX_COMPAT`). Le code ne
  contient aucune adresse absolue (l'éditeur de liens n'accepte que des
  relocations relatives) ; la table des relocations de base n'a qu'un
  bloc sans correction, qui permet à Windows de déplacer l'image. Aucune
  section n'est à la fois exécutable et modifiable. Le programme tourne
  sur la pile du fil principal, réservée à 256 Mo par l'en-tête.
- Pile épuisée, comme la bibliothèque de Rust (donc le socle) : un
  gestionnaire d'exceptions (`AddVectoredExceptionHandler`) écrit
  « thread 'main' (n° du fil) has overflowed its stack » sur la sortie
  d'erreur, puis laisse Windows arrêter le programme avec le code
  `0xC00000FD` ; `SetThreadStackGuarantee` lui garde 20 Ko de pile.
- Console : comme Rust, `GetConsoleMode` décide. Vers une console, le
  texte UTF-8 devient de l'UTF-16 (`MultiByteToWideChar`) écrit par
  `WriteConsoleW`, par morceaux de 1 Ko au plus coupés entre deux
  caractères ; la page de code de la console n'est pas touchée. Vers un
  fichier ou un tuyau, les octets UTF-8 partent tels quels (`WriteFile`).
- Vérifié sur un vrai Windows par la CI (run 51825612586, image GitHub
  `windows-latest`) : 52 programmes sans runtime, ceux des tests du
  niveau 4, y donnent la sortie, les erreurs et le code de retour de
  l'interpréteur, dont les erreurs (code 1), la sortie fermée (code 141)
  et la pile épuisée (exactement la ligne de Rust, comme le socle, puis
  le code `0xC00000FD`) ; fib tourne aussi dans une copie dont l'adresse
  préférée est déjà prise (0x7FFE0000), que Windows doit donc déplacer.
  Dans une vraie console, un texte accentué avec une ligne de 2 501
  caractères (coupée par morceaux au milieu d'un « € ») s'affiche
  exactement, sans runtime comme avec le socle, et la page de code de la
  console (437 sur cette machine) reste la même.
- Les tests de l'éditeur de liens vérifient la structure de l'exécutable
  (importations, relocations, sections, somme de contrôle). En local, sous
  Wine (la CI, elle, compile ces programmes et les lance sur le vrai
  Windows) : les tests du niveau 4 de Linux, avec les mêmes programmes,
  comparent l'interpréteur, le niveau 4 et le socle ; fib tourne chargé à
  quatre adresses
  (0x140000000, 0x180000000, 0x200000000, 0x7FF612340000). Les trois tests
  propres à Linux (en-tête ELF, instructions écrites à la main, conteneur
  vide) y sont marqués « ignored », pas réussis. Wine diffère du vrai
  Windows sur trois points, que les tests acceptent : la pile épuisée y
  finit avec le code 1 (Wine ne tient pas compte de
  `SetThreadStackGuarantee` sur le fil principal, et son propre
  répartiteur d'exceptions déborde après le message ; le socle, dont le
  programme tourne sur un second fil, y finit avec 9) ; il ne lance pas
  une copie à l'adresse préférée déjà prise dans l'installation minimale
  des tests (il passe alors par son `start.exe`) ; il n'y a pas de
  console, donc `WriteConsoleW` n'est essayé que sur le vrai Windows.
- Non testé : un vrai Windows en local ; les caractères hors du plan de
  base (𝄞) dans une console ; Defender et SmartScreen sur la machine d'un
  utilisateur (l'exécutable n'est pas signé).

## Le socle

`fari compiler` cherche le socle dans cet ordre :

1. le fichier donné après `--socle` ;
2. la variable d'environnement `FARI_SOCLE` ;
3. le fichier `fari-socle-<cible>` à côté de l'exécutable `fari` ;
4. dans l'arbre de compilation de Fari
   (`target/<triple de la cible>/socle/fari-socle`) ;
5. sinon, dans la release GitHub de la même version de Fari : il est
   téléchargé une seule fois, avec son empreinte SHA-256 vérifiée, puis
   gardé dans le cache (`~/.cache/fari/socles/<version>/`).

Pour le construire depuis les sources (ici pour x86-64 ; pour ARM64,
remplacer `x86_64` par `aarch64`) :

```sh
rustup target add x86_64-unknown-linux-musl
cargo build -p fari-runtime --bin fari-socle --profile socle --target x86_64-unknown-linux-musl
```

Pour construire le socle d'un autre processeur que celui de la machine, il
n'y a pas besoin de compilateur C pour lui : l'éditeur de liens livré avec
Rust suffit, car le socle est statique.

```sh
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
  cargo build -p fari-runtime --bin fari-socle --profile socle --target aarch64-unknown-linux-musl
```

Le socle Windows (`fari-socle.exe`) se construit depuis Linux avec MinGW
(sous Debian ou Ubuntu : `apt install gcc-mingw-w64-x86-64`) :

```sh
rustup target add x86_64-pc-windows-gnu
cargo build -p fari-runtime --bin fari-socle --profile socle --target x86_64-pc-windows-gnu
```

Les socles macOS se construisent sur un Mac (il faut le SDK d'Apple, livré
avec Xcode ou ses outils en ligne de commande). La tâche de release les
joint aux releases, et `fari compiler` les télécharge sur n'importe quel
système :

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build -p fari-runtime --bin fari-socle --profile socle --target aarch64-apple-darwin
cargo build -p fari-runtime --bin fari-socle --profile socle --target x86_64-apple-darwin
```

Son `build.rs` laisse de la place dans l'en-tête de l'exécutable
(`-headerpad`), où `fari compiler` ajoute les commandes de chargement des
segments du programme.

## Windows

- `fari compiler --cible windows-x86_64` produit un `.exe` (Windows 10 ou
  plus récent, 64 bits) depuis Linux. Il n'importe que des DLL de Windows
  lui-même (`KERNEL32`, `msvcrt`, `ntdll`) : rien à installer à côté.
- Le code du programme est ajouté au socle dans de nouvelles sections
  (`.fari_tx`, `.fari_ro`, `.fari_rw`) ; ses relocations sont relatives,
  l'exécutable garde donc l'adresse de chargement au hasard (ASLR).
- Windows n'a pas de signaux : une récursion sans fin s'arrête avec le
  même message que sous Linux, et l'exception `0xC00000FD` (débordement
  de pile).

## macOS

> **État : essayé sur un vrai Mac à puce Apple** (CI, run 51622800575 :
> image GitHub `macos-15-arm64`, macOS 15.8.3). Le socle y est construit ;
> le corpus est compilé sous Linux avec ce socle, puis ses 652 programmes
> y sont lancés : 326 pour ARM64, directement, et 326 pour x86-64, par
> Rosetta 2, dont les listes, les dictionnaires, `por cadhuna`, les
> fonctions prédéfinies (`lire` et `ecrire` compris) et les méthodes des
> textes. Pour chacun, `codesign --verify --strict` accepte la signature,
> et la sortie, les erreurs et le code de retour sont ceux de
> l'interpréteur, y compris la pile épuisée (message de Rust, arrêt par un
> signal) et la sortie fermée (code 141). Les programmes y tournent sans
> entrée : `entree` avec du texte sur l'entrée standard, et les erreurs
> dont le message vient du système (fichier absent), n'y ont pas été
> essayés. Pas encore essayé non plus : un vrai Mac Intel, un programme
> compilé sur le Mac même.
>
> **Reçu par téléchargement : bloqué.** Un seul essai, le 27/12/2026, sur
> un Mac Apple M5 (macOS 27.2.1, sans Rosetta), avec une archive zip reçue
> par messagerie. Les 4 programmes ARM64 ont été arrêtés avant d'écrire
> quoi que ce soit (voir plus bas) ; les 4 programmes x86-64 n'ont pas pu
> être lancés, faute de Rosetta. Aucun résultat n'a donc été comparé sur ce
> Mac, ni sur une version de macOS plus récente que celle de la CI.

- `fari compiler --cible macos-aarch64` (Mac à puce Apple, macOS 11 ou
  plus récent) ou `--cible macos-x86_64` (Mac Intel, macOS 10.12 ou plus
  récent) produit un exécutable pour Mac, depuis n'importe quel système.
- macOS n'admet pas d'exécutable statique : le programme ne dépend que de
  la bibliothèque du système (`/usr/lib/libSystem.B.dylib`), présente sur
  tout Mac. Rien d'autre à installer.
- Le code du programme est ajouté au socle dans de nouveaux segments
  (`__FARI_TX`, `__FARI_RO`, `__FARI_RW`), placés avant `__LINKEDIT`, qui
  est décalé ; ses relocations sont relatives, l'adresse de chargement
  reste au hasard.
- L'exécutable est **signé ad hoc** (signature sans certificat, comme
  celle que pose l'éditeur de liens d'Apple) : sans signature valide, un Mac
  à puce Apple refuse de lancer un programme. Sur un vrai Mac,
  `codesign --verify --strict` l'accepte (vérifié par la CI).
- **Limite : il n'est pas notarié par Apple.** Reçu par téléchargement,
  il est bloqué par Gatekeeper, faute de notarisation. Constaté sur 4 programmes ARM64 sur 4 dans l'essai du 27/12/2026 :
  quarantaine présente, signature ad hoc valide (`codesign`), avis de
  Gatekeeper « rejected » (`spctl`), programme arrêté par le signal 9 avant
  toute sortie. En dehors de la CI, aucune autre façon de le recevoir ou de
  le lancer n'a été essayée.

## Tests

`tests/compilation.rs` exécute chaque programme de son corpus **deux fois**,
interprété puis compilé. Il compare la sortie, les erreurs et le code de
retour, qui doivent être identiques. Il vérifie aussi que l'exécutable
n'a besoin de rien : il le lance dans un conteneur dont la racine est vide
(bubblewrap, ou Docker `FROM scratch`).

Les tests visent la machine qui les lance. Pour un autre processeur, avec
l'émulateur qemu, ou pour Windows, avec Wine :

```sh
FARI_TEST_CIBLE=linux-aarch64 FARI_TEST_LANCEUR=qemu-aarch64 cargo test --test compilation
wineserver -p && wine wineboot    # une fois : serveur Wine permanent
FARI_TEST_CIBLE=windows-x86_64 FARI_TEST_LANCEUR=wine cargo test --test compilation
FARI_TEST_CIBLE=macos-aarch64 FARI_SOCLE=fari-socle-macos-aarch64 cargo test --test compilation
```

Les programmes que le mode automatique compile sans runtime le sont aussi
avec `--socle` : les deux exécutables doivent faire comme l'interpréteur.
`tests/compilation/autonome.rs` vérifie en plus le niveau 4 lui-même :
fib(27) et les opérandes négatifs, chaque erreur des entiers, les réels,
les fonctions prédéfinies et leurs erreurs, les copies des variables du
niveau principal, la racine d'un négatif (même message et même code de
sortie qu'avec le socle), les textes (`tests/compilation/autonome/textes.rs` :
opérations, mises en texte, erreurs, programmes au hasard, mode
instrumenté, mémoire épuisée, tailles impossibles, charge), la fonction
qui finit sans rendre, `lever`, les boucles, les modules, la pile épuisée,
la sortie fermée, l'en-tête ELF (moins de 8 Ko, pas d'interpréteur ni de
table dynamique), le désassemblage des instructions écrites à la main
(objdump ou llvm-objdump), l'exécution dans un conteneur vide, et les refus. Pour Windows, les
mêmes tests tournent sous Wine, sauf les trois propres à Linux (en-tête
ELF, instructions écrites à la main, conteneur vide), marqués « ignored »
d'après `FARI_TEST_CIBLE` (`build.rs`) ; `autonome_windows_fib` y ajoute
l'image déplacée, `autonome_windows_console` la console (voir
[Windows x86-64](#windows-x86-64)). `autonome_arrondis_cas_limites`
compare les arrondis sur leurs cas limites sur chaque système.

Les tests des listes et des dictionnaires typés (`listes_*` et `dicts_*`
de `tests/compilation.rs`, `tests/listes_typees.rs`,
`tests/listes_imbriquees.rs`, `tests/dicts_types.rs`) tournent avec le
**contrôle des marques** (`FARI_CONTROLE_MARQUES=1`, réservé aux tests) :
l'interpréteur, et le code compilé avec cette variable, vérifient après
chaque instruction et au début de chaque `si damno` qu'aucune liste (ni
aucun dictionnaire) accessible par une variable n'attend encore le type de
sa place ; sinon,
un message et le code de sortie 70. `FARI_CONTROLE_MARQUES=oubli`
n'efface jamais les marques, pour éprouver le contrôle lui-même.

Le serveur Wine permanent évite que les messages des processus que Wine
lance en arrière-plan (son `explorer.exe`, sans écran) n'arrivent dans les
erreurs d'un programme essayé.

`FARI_TEST_EXPORT=dossier` y copie chaque programme compilé du corpus avec
ce que l'interpréteur a produit. Sans lanceur pour un autre système, les
programmes sont seulement compilés et exportés (c'est le cas pour macOS,
dont le socle, construit sur un Mac, est donné par `FARI_SOCLE`). La CI
fait tourner le corpus sur Linux x86-64 et sur un vrai processeur ARM64 ;
elle compile aussi le corpus pour Windows, puis lance les programmes
exportés sur un vrai Windows et compare (y compris la pile épuisée et la
sortie fermée), et lance dans une vraie console ceux qui écrivent des
accents, en lisant l'écran. Pour macOS, elle construit le socle sur un Mac, compile
le corpus sous Linux avec lui, puis lance les programmes sur un vrai Mac à
puce Apple (ARM64 directement, x86-64 par Rosetta 2), vérifie chaque
signature avec `codesign` et compare de même.

## Différences voulues

### La profondeur de récursion

Le programme compilé tourne avec une pile de 256 Mo (réservée, occupée
seulement au besoin). Une récursion très profonde, qui épuiserait la pile
de l'interpréteur, aboutit donc compilée : `f(100000)` marche, là où
l'interpréteur s'arrête bien avant. Une récursion sans fin épuise les deux
de la même façon, avec le même message (`thread 'main' has overflowed its
stack`) et le même arrêt.

### La profondeur d'imbrication des listes

Pour la même raison, une liste imbriquée très profondément (une liste dans
une liste, des dizaines de milliers de fois) s'affiche et se compare
compilée, là où l'interpréteur peut épuiser sa pile. Sa libération ne
récurse pas : même un million de niveaux se libère sans risque.

### La racine d'un négatif

L'interpréteur calcule `racine(-4)` en nombres complexes et écrit `2i`. Un
programme compilé, sans runtime comme avec le socle, s'arrête à cet appel :
la sortie déjà écrite, puis sur la sortie d'erreur

```
✦ Sagrament rompu — [prog.fari] Ligne 2 — le résultat complexe de « racine » pour -4 : pas encore pris en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).
```

et le code de sortie 1. Le test `autonome_racine_d_un_negatif` vérifie que
les deux exécutables donnent exactement la même chose (sortie, message,
code), pour un réel et pour un entier, et que l'interpréteur, lui, écrit
le nombre complexe.

### `arguments()`

Dans un programme compilé, `arguments()` commence par le chemin de
l'exécutable, comme dans un programme empaqueté (`fari --empaqueter`),
là où l'interpréteur donne le nom du script. Les arguments qui suivent
sont les mêmes.

## Mémoire des listes et des dictionnaires

La mémoire d'une liste ou d'un dictionnaire est rendue dès que plus rien
ne le désigne (comptage de références). Une liste qui se contient
elle-même (`l.ajouter(l)`), ou des listes et dictionnaires qui se
contiennent les uns les autres, ne sont jamais rendus : ils restent en
mémoire jusqu'à la fin du programme. Ils se comportent pour le reste comme
dans l'interpréteur : affichage `[1, [...]]` ou `{moi: {...}}`, égalité
avec eux-mêmes, et « Comparaison impossible : structure circulaire » si
l'on compare deux structures circulaires distinctes.

## Limites actuelles

- Cinq cibles : Linux x86-64 et ARM64, Windows x86-64, macOS ARM64 et
  x86-64. Pas encore Windows ARM64 ni Linux sur d'autres processeurs.
- macOS : essayé seulement sur un Mac à puce Apple sous macOS 15 (le
  x86-64 par Rosetta 2, pas sur un vrai Mac Intel). Les programmes ne
  sont pas notariés : reçus par téléchargement, ils sont bloqués par
  Gatekeeper (voir [macOS](#macos)).
- Le socle n'est téléchargé que pour une version publiée avec lui : les
  releases le joignent à partir de la 2.32.0. Pour une version de
  développement, on le construit depuis les sources.
- La mémoire du compilateur croît plus vite que la longueur du niveau
  principal, sans runtime comme avec le socle. Mesuré sous Linux x86-64,
  avec un `fari` construit en mode debug, sur un programme qui répète une
  affectation de réel, un calcul d'entier et un `dist` : 2 400 lignes
  demandent 205 Mo sans runtime et 799 Mo avec le socle ; 4 800 lignes,
  634 Mo sans runtime. Les tests au hasard emploient donc des programmes
  courts.
- Les arrondis passent par libm (`fari-commun`), les mêmes partout, sauf
  dans le module science de l'interpréteur : les arrondis de grandeurs
  avec unités (`arrondir`, `plancher`, `plafond`, `troncature`) gardent
  ceux de la bibliothèque du système. Un `fari.exe` construit avec
  mingw-w64 y arrondirait 0.49999999999999994 à 1. Les releases ne
  publient pour Windows que le socle, pas l'interpréteur, et ce module
  n'est pas compilé (voir plus haut).
- Sous Windows, le programme de charge des textes (voir
  [Textes sans runtime](#textes-sans-runtime)) est plus lent sans runtime
  qu'avec le socle : 535 ms contre 267 ms sur le vrai Windows de la CI
  (run 51857110803), alors que sous Linux x86-64 il l'est moins (1,48 s
  contre 4,25 s). La cause n'est pas mesurée ; une hypothèse est que chacun
  de ses 300 textes de 1 Mo, au-delà de 64 Kio, demande ses pages à
  Windows puis les lui rend (`VirtualAlloc`, `VirtualFree`).
- Une boucle sur les index d'un texte (`t[i]` pour `i` de 1 à
  `longueur(t)`) est quadratique : chaque `t[i]` compte les caractères
  depuis le début du texte (depuis la fin pour un index négatif). Mesuré
  sous Linux x86-64 sur « é日a😀 » répété, en comptant les « 日 » :
  10 000 caractères en 0,22 s, 20 000 en 0,85 s, 40 000 en 3,4 s. Le
  socle (0,80, 3,6 et 13,2 s) et l'interpréteur (0,27, 1,05 et 5,6 s,
  construit en mode release mais sans LTO) le sont aussi. Pour parcourir
  un texte, `por cadhuna c in t` fait un seul passage : 2 000 001
  caractères en 61 ms.
- `in` sur un texte reste plus lent que dans le socle (la recherche de la
  bibliothèque de Rust) : sous Linux x86-64, deux recherches prennent
  environ 0,07 s contre 0,04 s dans un texte de 10 000 001 octets où le
  motif est presque présent partout, et 0,027 s contre 0,007 s dans un
  texte courant de 9 600 003 octets.
