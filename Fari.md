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
- Tests : `cargo test --release` (80 tests, tous verts)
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
- Import : `querre "fichier"` (plat) ; **espace de noms** `querre "fichier" comme M`
  → `M.fonction(...)` / `M.variable` ; **sélectif** `querre a, b de "fichier"`
  (récursion mutuelle entre fonctions d'un module OK ; classes restent globales)
- Index base-1 pour positif (`lst[1]`=premier), négatif standard
  (`lst[-1]`=dernier)
- `ci fine` obligatoire pour tout bloc multi-lignes (sauf inline
  `si cond: body`)

### État langage : Fari 2.23 (types optionnels + messages d'erreur + slice-assign texte + sockets TCP/UDP + ActivityPub + GUI dialogues + GUI interactive + layout imbriqué + Agents IA + multi-agents)
Dernières corrections :
- Précédence puissance/unaire : `-2 ** 2 == -4` (convention math),
  `2 ** -1 == 0.5`
- Affectation de tranche sur listes : `lst[a..b] <- v` (+ bornes
  négatives, cibles composées `obj.attr[a..b] <- v`, sous-listes via
  Rc partagé)

### Concurrence — vrais threads (FAIT, 2026-07-12)
Modèle **mémoire partagée** : `Value` est `Send + Sync` (`Arc`/`Mutex`, cf. commit
« phase 1/2 »). Verbes :
- `partage(v)` → **cellule** partagée thread-safe. Méthodes : `.lire()`, `.ecrire(v)`,
  `.modifier(fonction)` (lecture-modification-écriture **atomique**, verrou tenu).
- `fil(fonction[, args…])` → lance un **vrai thread OS** (interpréteur neuf ensemencé
  avec l'environnement courant ; listes/dicts/cellules restent **partagés** — même `Arc`).
- `attendre_fil(f)` → joint et renvoie le résultat ; `attendre_fils([f…])` → liste.

Vérifié en live : 4 fils × 1000 `modifier` = **4000 exact** (atomicité, pas de perte) ;
accélération réelle **1,82×** (calcul lourd 4 fils). Régression : test threads vert.
Impl. : `Value::Cellule`/`Value::Fil` (value.rs) ; `fil_spawn`/`cellule_method`
(interpreter.rs) ; `partage`/`fil`/`attendre_fil`/`attendre_fils` (builtins/mod.rs).
⚠ Collisions évitées : `cellule`/`attendre`/`joindre` déjà pris (GUI/sleep/texte).

### Types optionnels + meilleurs messages d'erreur (FAIT, 2026-07-13)
Paramètres de fonction/méthode/lambda acceptent une **annotation de type
optionnelle**, vérifiée à l'appel (pas au parsing — permet les classes
définies plus loin dans le fichier) : `savir carre(x: entier): x * x`.
Types acceptés : les noms de `Value::type_name()` (`entier`, `reel`, `texte`,
`bool`, `liste`, `dict`, `ensemble`, `file`, `pile`, `octets`, `cellule`,
`fil`), `nombre` (alias entier **ou** réel), `quelconque`/`any` (tout type),
ou un nom d'archet (une sous-classe est acceptée pour une annotation parente).
Sans annotation : comportement inchangé (rétrocompatibilité totale — c'est un
ajout **opt-in**). `ast::Param { name, type_ann, default }` remplace le tuple
`(String, Option<Expr>)` partout (FuncDef/MethodDef/Lambda).

Corrigé au passage un vrai bug systémique : `Expr::Call`/`CallExpr`/
`MethodCall`/`New` ne portaient **aucun numéro de ligne** dans l'AST —
`call_function` recevait toujours `line=0`, donc toute erreur runtime déclenchée
*dans un appel* (paramètre manquant, erreur d'un builtin…) affichait
« Ligne 0 » au lieu de la vraie ligne. Les 4 variantes portent maintenant un
champ `line` réel, threadé jusqu'aux builtins (algo/math/system/navigator) —
correction large obtenue avec un diff mécanique (6 sites de construction dans
le parser).

Autres améliorations de messages :
- Arité stricte pour les fonctions (`savir`, pas les méthodes — rétrocompat) :
  trop d'arguments **et** paramètre manquant sont désormais des erreurs
  explicites citant le nom de fonction, le paramètre, attendu/reçu.
- Suggestions « Vouliez-vous dire « x » ? » (distance de Levenshtein,
  `error::suggest`) sur variable inconnue, attribut inconnu, méthode/attribut
  inconnu sur une instance, archet inconnu à l'instanciation. Le hint est un
  champ `FariError.hint`, ajouté à l'affichage (`Display`) mais **absent** du
  message capturé par `si damno e` (voir `tests/error_messages.rs`).
- Nouveau fichier `tests/error_messages.rs` (11 tests : lignes correctes,
  suggestions, arité, types) + section dédiée dans
  `tests/fari/regression.fari`.

### Affectation de tranche sur texte (FAIT, 2026-07-13)
`s[a..b] <- v` marche désormais aussi sur le **texte**, pas seulement les
listes (2.13). Le texte étant immuable (`String` simple, pas de conteneur
partagé), l'implémentation ne mute pas en place : elle reconstruit la chaîne
entière (splice de caractères pour un pas 1, remplacement 1-à-1 taille
imposée pour un pas ≠ 1 — mêmes bornes base-1/négatives que la lecture) puis
**réaffecte** la nouvelle chaîne via le même chemin que `s <- val` /
`l[i] <- val` / `obj.attr <- val` (nouvelle fonction `expr_to_assign_target`
qui convertit l'`Expr` cible de la tranche en `AssignTarget` classique).
Ce détour recursif gère gratuitement les cibles imbriquées : `noms[i][a..b]`,
`obj.champ[a..b]`. Cible non réassignable (ex. `f()[a..b] <- v`, résultat
d'appel) → erreur claire plutôt qu'un échec silencieux.
Tests : 3 cas dans `tests/lvalues.rs` (→ 24) + section dédiée dans
`tests/fari/regression.fari` (6 assertions).

### Sockets bruts : TCP + UDP (FAIT, 2026-07-14)
Nouveau module `src/builtins/net.rs`. Poignées entières (i64) sur
`Interpreter.tcp_streams`/`tcp_listeners`/`udp_sockets` (`HashMap<i64, …>`),
même schéma que les connexions SQL (`db_connections`) — compteur
`handle_next_id` (ex-`db_next_id`, renommé, partagé entre toutes les
ressources à poignée).
- **TCP client** : `connecter_tcp(hote, port)` → id ; `envoyer_tcp(id, données)`
  (texte ou `octets`) → nb d'octets écrits ; `recevoir_tcp(id[, max=4096[,
  timeout_ms]])` → `octets` (toujours bruts — `octets_vers_texte()` pour du
  texte) ; `fermer_tcp(id)`.
- **TCP serveur** : `ecouter_tcp(port[, hote="127.0.0.1"])` → id (défaut local
  uniquement ; `"0.0.0.0"` explicite pour ouvrir au réseau) ; `accepter_tcp(id[,
  timeout_ms])` → dict `{id, hote, port}` du client accepté (bloquant par
  défaut ; délai optionnel simulé en non-bloquant, `TcpListener` n'a pas de
  `set_read_timeout` natif) ; `fermer_ecoute_tcp(id)`.
- **UDP** : `socket_udp([hote="0.0.0.0", port=0])` → id (lié/bind ; port 0 =
  éphémère, façon client) ; `envoyer_udp(id, hote, port, données)` ;
  `recevoir_udp(id[, max[, timeout_ms]])` → dict `{donnees, hote, port}` ;
  `fermer_udp(id)`.
- Timeout expiré → message clair « délai dépassé » (pas l'errno OS brut).
  Erreurs réseau (connexion refusée, poignée invalide…) → `FariError::at`
  avec contexte (hôte:port, nom du verbe).
Tests : `tests/net.rs` (7, nouveau — aller-retour TCP/UDP via `fil` +
`cellule` de synchronisation dans le même script, pas de service externe ;
ports par plage dédiée pour éviter les collisions parallèles) + section
dédiée dans `regression.fari`. Suite complète : **167 tests Rust verts**.

### ActivityPub — serveur fédéré pur Rust (FAIT, 2026-07-15)
Nouveau module `src/activitypub/` (5 fichiers : `actor`, `crypto`, `delivery`,
`server`, `storage`, orchestrés par `mod.rs`). **Un acteur par appel** de
`ap_serveur_ecouter` — pas de multi-tenant, cohérent avec l'esprit « langage
de script » plutôt que plateforme d'hébergement. Aucun état côté
`Interpreter` : chaque verbe reçoit `(nom, domaine, chemin_bd)` et rouvre sa
propre connexion SQLite (même contrainte que les sockets bruts : `fil()` ne
fait traverser que les `Value` Fari, pas les ressources internes de
l'interpréteur — SQLite gère nativement l'accès concurrent multi-connexions,
ce qui rend ce choix sûr entre threads).

- **Identité** : clé RSA 2048 générée à la première utilisation (PKCS#8 privée
  + SPKI publique), persistée en SQLite. Document JSON-LD `Person` (`id`,
  `inbox`, `outbox`, `followers`, `following`, `publicKey`).
- **HTTP Signatures** (`rsa-sha256`, draft-cavage — le mécanisme d'auth S2S
  standard d'ActivityPub/Mastodon) : signature ET vérification RSA-SHA256
  complètes, digest de corps (`SHA-256=`), chaîne canonique
  `(request-target)`/`host`/`date`/`digest`. Clé publique distante acceptée en
  SPKI ou PKCS#1 (repli automatique) pour l'interopérabilité en lecture.
- **Serveur** (`tiny_http`, bloquant — à lancer via `fil(...)`, comme un
  serveur TCP brut) : WebFinger, profil d'acteur, inbox (POST, vérifie la
  signature, traite Follow/Undo/Accept/Create, auto-accepte les Follow),
  outbox/followers/following (collections `OrderedCollection`). Arrêt propre
  optionnel via une `cellule` (poll 200 ms).
- **Verbes** : `ap_acteur_creer`/`ap_acteur_info`, `ap_publier_note` (Create
  signé, livré à tous les abonnés), `ap_suivre` (Follow signé, résolution
  `@user@domaine` via WebFinger ou URI directe), `ap_abonnes`/`ap_suivis`,
  `ap_boite_reception`/`ap_boite_envoi`, `ap_resoudre`, `ap_serveur_ecouter`.
- **Deux bugs réels trouvés et corrigés en testant** (pas seulement des
  ajustements de test) :
  1. **Race TOCTOU** dans `get_or_create_actor` : deux connexions (le thread
     serveur qui démarre + un appel explicite au même instant) peuvent voir
     "n'existe pas" avant qu'aucune n'ait inséré → `UNIQUE constraint
     failed`. Fix : `INSERT OR IGNORE` + relecture systématique (renvoie
     toujours la ligne canonique, quelle que soit la connexion "gagnante").
  2. **Interblocage circulaire** : le serveur est mono-thread (une requête à
     la fois). Si l'auto-Accept d'un Follow était livré *synchronement*
     depuis le gestionnaire d'inbox, et que le pair distant devait, pour
     vérifier NOTRE signature, faire un GET sur NOTRE propre serveur — celui-ci
     restait bloqué sur la requête en cours et ne pouvait pas répondre.
     Fix : livraison de l'auto-Accept sur un thread détaché
     (`std::thread::spawn`), le gestionnaire d'inbox répond immédiatement.
- Crates ajoutées : `rsa` (features `sha2`, `pem`), `tiny_http` — `sha2`/
  `base64`/`rand`/`uuid` étaient déjà des dépendances.
- Tests : `tests/activitypub.rs` (3, nouveau — aller-retour follow/accept/
  publish/receive entre deux acteurs locaux avec vraie crypto ; WebFinger +
  profil + résolution ; rejet d'une requête non signée, vérifié 401).
  Stabilité vérifiée sur plusieurs exécutions répétées. Suite complète :
  **170 tests Rust verts**.
- Portée assumée : un seul acteur par processus (pas de fédération
  multi-tenant), politique d'auto-acceptation des Follow fixe (pas de
  modération), Like/Announce/Delete/Update stockés génériquement dans la
  boîte de réception sans traitement sémantique dédié. Interopérabilité avec
  de vraies instances Mastodon non testée en direct (nécessiterait un accès
  réseau externe) — la vérification la plus forte possible dans cet
  environnement est le pipeline complet Fari-à-Fari (vraie crypto, vrai
  HTTP, vrais documents JSON-LD).

### GUI — boîtes de dialogue, pur Rust (FAIT, 2026-07-16, vérifié visuellement le 2026-07-17)
Nouveau `src/gui.rs` (`egui`/`eframe` 0.35, X11/Wayland via `winit`). Scope
volontairement limité au **tier sûr** discuté avec Adam (boîtes de dialogue
bloquantes) — le tier « fenêtre interactive avec callbacks Fari » n'a pas été
attaqué : il exigerait que la boucle d'événements native rappelle
l'interpréteur en cours d'exécution, un vrai changement d'architecture
(pointeur brut/unsafe documenté, ou refonte) au risque et effort nettement
supérieurs, à rediscuter séparément si utile.
- **Modèle bloquant** : chaque verbe ouvre une fenêtre, attend sa fermeture
  (bouton ou croix), renvoie une valeur — aucun callback, aucune boucle
  d'événements côté script, aucun rappel réentrant dans l'interpréteur, aucun
  code `unsafe`.
- **Verbes** : `gui_message(titre, texte)` ; `gui_confirmer(titre, texte)` →
  bool ; `gui_saisir(titre, label[, defaut])` → texte ou `nul` si annulé ;
  `gui_formulaire(titre, champs)` → dict ou `nul` si annulé (`champs` = liste
  de dicts `{nom, label, type, defaut, options}`, types : `texte`/`entier`/
  `reel`/`case`/`liste`).
- ✅ **Vérifié visuellement le 2026-07-17** : `gui_message("Salut", "Bonjour
  depuis Fari !")` relancé dans ce même bac à sable une fois qu'Adam a eu une
  fenêtre Linux/Crostini fonctionnelle sur son Chromebook (après redémarrage
  — le blocage précédent était un bug ChromeOS/Crostini, erreur 74
  `START_LXD_FAILED_SIGNAL`, pas un problème de code ou de rendu). Fenêtre
  affichée correctement (titre, texte, bouton OK), fermeture normale.
- Tests : 6 tests unitaires dans `src/gui.rs` (`parse_field_specs`,
  `build_result_dict` — la logique qui peut réellement contenir MES bugs,
  séparée du rendu egui lui-même, mature et déjà largement testé en amont).
  Suite complète : **176 tests Rust verts** (dont ces 6 nouveaux).
- Crates ajoutées : `eframe` (feature `x11`), `egui` 0.35.

### GUI — fenêtre interactive avec callbacks, tier 2 (FAIT, vérifié visuellement le 2026-07-17)
Nouveau builtin unique `gui_fenetre(titre, widgets, etat)`. Contrairement à
l'hypothèse initiale (qui envisageait un `unsafe` — raw pointer — pour
contourner une contrainte `'static` supposée du trait `eframe::App`),
vérification faite sur le code source vendored d'`eframe`/`winit` : **aucun
`unsafe` n'est nécessaire**. `AppCreator<'app>`/`run_native`/`GlowWinitApp`/
`WgpuWinitApp`/`WinitApp`/`run_app_on_demand` sont tous génériques sur une
durée de vie empruntée, jamais figée à `'static` ; et `NativeOptions::default().run_and_return
== true` (déjà le mode utilisé par le tier 1) bloque le thread appelant dans
sa propre boucle d'événements — donc `FenetreApp<'a>` porte simplement
`interp: &'a mut Interpreter`, exactement comme `filtrer`/`cartographier`
(`src/builtins/algo.rs`) reçoivent `&mut Interpreter` pour rappeler une
lambda Fari.
- **Widgets** (liste de dicts, rendus verticalement, pas de layout imbriqué
  en v1) : `etiquette` (statique ou réactive via `cle`, flag `gros`),
  `bouton` (`on_clic` zéro-argument, flag `ferme` — annulable si le callback
  retourne explicitement `faux`, pattern « Valider mais rester ouvert si
  erreur »), `case` (bool), `champ_texte` (texte, buffer local pour ne pas
  perturber la frappe), `curseur` (slider numérique, réel par défaut, flag
  `entier`), `liste` (combo), `separateur`.
- **`etat`** : dict Fari passé par le script, **déjà partagé** (`FariDict` =
  `Arc<Mutex<...>>` en interne depuis la refonte concurrence) — aucune
  nouvelle primitive de partage. Un thread Fari (`fil`) mutant le même dict
  en parallèle voit ses changements reflétés dans la fenêtre (`request_repaint_after`
  ~10Hz) et vice-versa. Les callbacks capturent `etat` par closure lexicale
  normale, pas besoin de le passer en argument.
- **Erreur dans un callback** : propagée comme `Err` de `gui_fenetre` après
  fermeture de la fenêtre, attrapable par `assaier/si damno` côté script.
- ✅ **Vérifié visuellement le 2026-07-17** : script `.fari` de bout en bout
  avec compteur (`incrementer` incrémente `etat["n"]` en live), champ texte,
  case, curseur et combo. Scénario de validation testé explicitement :
  premier clic sur « Valider » avec champ vide → callback renvoie `faux` →
  fenêtre reste ouverte (confirmé) ; second clic avec champ rempli → ferme
  normalement (confirmé). Curseur re-testé isolément avec callback tracé à
  chaque frame : ~60 événements `on_change` sur un seul glissement continu,
  toutes les valeurs intermédiaires reçues correctement, entier arrondi.
- Tests : 11 tests unitaires dans `src/gui.rs` (`parse_widget_specs`,
  `default_for`, `seed_defaults` — logique pure, séparée du rendu egui).
  Suite complète : **187 tests Rust verts**.

### Agents IA — appel de Claude + boucle d'outils (FAIT, vérifié en conditions réelles le 2026-07-18)
Nouveau module `src/ia.rs`. « Agents IA » était une ligne de brainstorming
jamais précisée depuis le tout premier commit du projet ; portée définie
après examen du projet (pas de nouvelle dépendance : `ureq`/`serde_json`
déjà présents, réutilise le pattern de callback Fari-depuis-Rust déjà établi
par `filtrer`/`cartographier` et `gui_fenetre`). API Anthropic en HTTP brut
(pas de SDK Rust officiel) : `POST https://api.anthropic.com/v1/messages`,
headers `x-api-key`/`anthropic-version: 2023-06-01`.
- **`ia_demander(prompt, options?)`** — appel simple, renvoie le texte de la
  réponse. `options` : `systeme`, `modele` (défaut `claude-opus-4-8`),
  `max_jetons` (défaut 4096), `reflexion` (active `thinking: adaptive`).
- **`ia_agent(prompt, outils, options?)`** — boucle agentique (tool use).
  `outils` : liste de dicts `{nom, description, schema, fonction}` où
  `schema` est un JSON Schema écrit directement en syntaxe Fari (dict/liste)
  et `fonction` une fonction Fari prenant le dict d'arguments du LLM. Boucle
  jusqu'à `max_iterations` (défaut 10) : à chaque `tool_use`, l'outil Fari
  correspondant est rappelé via `interp.call_user_func` (même mécanisme que
  `gui_fenetre`), son résultat sérialisé en JSON comme `tool_result`. Erreur
  d'un outil Fari → propagée normalement (`assaier/si damno` côté script).
  Clé lue via `ANTHROPIC_API_KEY` (variable d'environnement, comme
  `env_var`/`variable_systeme`) — erreur claire si absente.
- **Limite connue (v1)** : pas de streaming — requête HTTP bloquante
  classique (`ureq`), comme le reste du client HTTP de Fari. Le streaming
  SSE serait une extension bien plus lourde, hors scope de ce premier jet.
- ✅ **Vérifié en conditions réelles le 2026-07-18** avec une vraie clé API
  d'Adam et du crédit réel : `ia_demander("...")` → réponse texte correcte
  reçue de `claude-opus-4-8`. `ia_agent(...)` avec un outil Fari `addition` →
  trace ajoutée dans la fonction Fari confirmant l'appel réel (arguments
  `{a: 47, b: 55}` reçus du modèle, pas de calcul mental côté LLM), résultat
  final correct (« 47 plus 55 font 102 »). Boucle complète confirmée : requête
  HTTP → bloc `tool_use` → `call_user_func` → `tool_result` → réponse finale.
  Chemin d'erreur aussi vérifié en amont (solde insuffisant → message clair
  de l'API correctement remonté). `modele` overridable confirmé (ex.
  `claude-fable-5` à la place du défaut `claude-opus-4-8`).
- Tests : 8 nouveaux tests unitaires dans `src/ia.rs`. **195 tests Rust
  verts.**

### Agents IA — tier 3, multi-agents persistants (FAIT, vérifié en conditions réelles le 2026-07-18)
Suite du tier 2. **Aucune primitive « multi-agent » séparée** : un agent
persistant a un historique de conversation qui survit entre appels, et
« parler à un autre agent » devient juste un outil de plus (une fonction Fari
qui appelle `ia_envoyer` sur la poignée d'un autre agent) — la communication
inter-agents tombe entièrement de la composition, aucun canal/messagerie à
inventer. La réentrance (un outil en cours d'exécution qui appelle
`ia_envoyer` sur un autre agent) est une récursion normale de l'interpréteur,
séquentielle sur un seul thread — même mécanique que n'importe quel appel de
fonction Fari imbriqué.
- **`ia_creer_agent(systeme, outils?, options?) -> poignée (entier)`** —
  crée un agent persistant. Même schéma de poignée `i64` que
  `Interpreter.db_connections`/`tcp_streams`/`udp_sockets`
  (`handle_next_id` partagé, `src/interpreter.rs`).
- **`ia_envoyer(poignee, message) -> texte`** — envoie un message, poursuit
  la conversation de cet agent. Détail d'implémentation notable : l'état de
  l'agent est retiré de `Interpreter.ia_agents` avant l'appel (puis toujours
  réinséré, y compris en cas d'erreur) car la boucle d'outils a besoin de
  `&mut Interpreter` en entier pour rappeler les outils — impossible de
  garder un emprunt actif sur la map pendant ce temps.
- **`ia_historique(poignee) -> liste`** — introspection, retourne l'historique
  brut des messages (utile pour observer/déboguer une conversation
  multi-agents).
- **`ia_fermer_agent(poignee)`** — libère la poignée (même verbe que
  `fermer_tcp`/`fermer_udp`).
- ✅ **Vérifié en conditions réelles le 2026-07-18** : script à deux agents
  (« coordinateur » avec un outil `demander_recherche`, « chercheur » séparé)
  — le coordinateur a appelé son outil, qui a relayé la question au
  chercheur via `ia_envoyer` **imbriqué à l'intérieur d'un outil déjà en
  cours d'exécution** (réentrance confirmée sans deadlock ni conflit
  d'emprunt), le chercheur a répondu correctement (« Canberra » à « quelle
  est la capitale de l'Australie ? »), la réponse est remontée au
  coordinateur qui a synthétisé la réponse finale. `ia_historique(chercheur)`
  confirme que chaque agent garde son propre historique indépendant (le
  chercheur n'a aucune trace de l'existence du coordinateur).
- Tests : 5 nouveaux tests unitaires dans `src/ia.rs` (création, poignée
  inconnue sur `ia_envoyer`/`ia_historique`, introspection, fermeture — état
  pur, sans réseau). **200 tests Rust verts.**

### `gui_fenetre` — layout imbriqué (FAIT, vérifié visuellement le 2026-07-18)
Trois nouveaux types de widgets conteneurs, imbriquables récursivement à
volonté : `ligne` (widgets côte à côte, `egui::Ui::horizontal`), `colonne`
(widgets empilés, `egui::Ui::vertical` — utile imbriquée dans une `ligne`,
le niveau racine étant déjà implicitement une colonne), `groupe`
(regroupement visuel encadré, titre optionnel, `egui::Ui::group`). Chacun
prend un champ `enfants` (liste de widgets, même format récursif).
- Le rendu est passé d'une boucle plate à une méthode récursive
  `FenetreApp::rendre_widget` ; `seed_defaults`/`collecter_champs_texte`
  traversent aussi récursivement les conteneurs. `text_buffers` (état local
  des `champ_texte`) est passé d'un `Vec` indexé par position à une
  `HashMap` indexée par `cle` — nécessaire dès que les widgets peuvent être
  imbriqués à des profondeurs variables.
- ⚠️ **Bug trouvé et corrigé pendant la vérification visuelle** : par défaut
  `ui.text_edit_singleline` réclame toute la largeur disponible ; deux
  `champ_texte` dans une même `ligne` faisaient que le premier engloutissait
  l'espace et poussait le second visuellement hors de la fenêtre. Corrigé en
  fixant une largeur bornée (150px) via `egui::TextEdit::singleline(...).desired_width(150.0)`.
  Fenêtre par défaut élargie à 640×420 (au lieu de 420×320) pour laisser de
  la place aux layouts côte à côte.
- ✅ **Vérifié visuellement le 2026-07-18** : script avec un groupe encadré
  « Profil » contenant une ligne de deux champs texte côte à côte, plus une
  ligne de deux colonnes côte à côte (case+curseur / liste) — layout
  correctement affiché après correction de largeur, valeurs remplies dans
  tous les widgets imbriqués récupérées correctement dans l'état final.
- Tests : 5 nouveaux tests unitaires (parsing récursif, valeurs par défaut,
  traversée des conteneurs). **205 tests Rust verts.**

### Bug corrigé — historique d'agent persistant corrompu par un échec d'outil (2026-07-18, Fari 2.23.1)
Trouvé en relisant `src/ia.rs` (chasse aux bugs demandée par Adam, ciblée sur
le code le plus récent/le moins éprouvé du projet — pas de tâche « reste à
faire » concrète par ailleurs). Aucun test ne l'avait détecté : les tests
unitaires existants sur `ia_agent`/`ia_envoyer` ne testent que la logique
pure (parsing, options), jamais la boucle d'outils elle-même (qui nécessite
un vrai appel réseau pour être exercée de bout en bout).
- **Le bug** : dans `executer_boucle`, si un outil échoue (nom d'outil
  inconnu appelé par le modèle, ou erreur Fari dans la fonction outil), le
  `?` propageait l'erreur *avant* d'avoir ajouté le tour `tool_result`
  correspondant à l'historique. Sans conséquence pour `ia_agent` (état
  éphémère, jeté de toute façon), mais pour `ia_envoyer` (état
  **persistant**) : l'historique restait bloqué avec un `tool_use` sans
  réponse. L'API Anthropic exige un `tool_result` pour chaque `tool_use` du
  tour précédent — toute requête suivante sur cet agent aurait échoué avec
  une erreur HTTP confuse (400) au lieu d'une erreur Fari claire, rendant
  l'agent **définitivement inutilisable** même après correction du script.
- **La correction** : nouvelle fonction `executer_tour_outils` — produit un
  `tool_result` pour *chaque* bloc `tool_use` du tour, même en cas d'erreur
  (`is_error: true`, message de l'erreur comme contenu), avant de propager
  la première erreur rencontrée. L'historique reste toujours valide côté
  API ; l'erreur Fari continue d'être attrapable normalement par
  `assaier/si damno`.
- Tests : 4 nouveaux tests unitaires sur `executer_tour_outils` (outil
  inconnu, succès, blocs non-`tool_use` ignorés, plusieurs blocs dont un en
  échec — vérifie que *tous* reçoivent un `tool_result`). **209 tests Rust
  verts.**

### Chasse aux bugs élargie au reste du projet (2026-07-19, Fari 2.23.2)
Sur demande explicite d'Adam, recherche déléguée à deux agents en parallèle
sur des zones non encore auditées cette session (`interpreter.rs`,
`value.rs`, `algo.rs`, `net.rs`, `io.rs`, `activitypub/`) — même famille de
piège que le bug précédent : état partagé/persistant qui reste incohérent
si une erreur survient en cours d'opération. Trois bugs réels confirmés et
corrigés (Fari-Navigator laissé de côté, statut « complet » inchangé) :

- **`interpreter.rs` — pile d'appels désynchronisée** (`call_user_func`,
  `call_module_func`, `call_instance_method`) : l'évaluation de la valeur
  par défaut d'un paramètre manquant (`self.eval_expr(&expr)?`) pouvait
  échouer *entre* `push_fn()` et `pop_fn()` sans jamais dépiler — contrai-
  rement aux autres branches d'erreur de ces mêmes fonctions, qui appellent
  déjà `pop_fn()` avant de propager. Exemple : `savir f(x, y = 1/0): ...`
  puis `f(5)` (y non fourni → évaluation du défaut échoue) laissait un
  cadre fantôme sur la pile, indéfiniment (l'`Env` est persistant entre
  appels) — variables qui « fuient » entre appels sans rapport, pile qui
  grandit à chaque occurrence. Corrigé aux trois endroits (même filet que
  les branches déjà correctes).
- **`algo.rs` — deadlock potentiel dans `grouper_par`/`compter_si`/`tout`/
  `aucun`/`certains`** : ces cinq fonctions itéraient directement sur
  `liste.0.lock().unwrap().iter()` en gardant le verrou pendant tout
  l'appel de la lambda Fari (extension de durée de vie des temporaires
  dans un `for`) — contrairement à `filtrer`/`cartographier`/`reduire`/
  `partition`/`trier_par`, qui clonent puis relâchent le verrou avant
  d'itérer. Une lambda qui referme sur la même liste (récursion, ou juste
  une autre méthode sur la même liste) provoquait un **deadlock permanent**
  (`Mutex` non réentrant). Corrigé en alignant les cinq fonctions sur le
  pattern déjà correct des autres.
- **`activitypub/server.rs` — DoS auto-infligé par auto-référence** (⚠️
  sécurité, exposé au réseau) : le serveur HTTP d'un acteur est mono-thread
  (une requête à la fois). La vérification de signature (`fetch_public_key`
  sur le `keyId` de l'en-tête `Signature`) et le traitement d'un `Follow`
  (`fetch_actor` sur l'`actor` de l'activité JSON, potentiellement forgé)
  faisaient un GET HTTP synchrone sans jamais vérifier que le domaine cible
  n'était pas... le serveur lui-même. Une requête forgée avec un `keyId`/
  `actor` pointant vers le propre domaine du serveur le faisait attendre
  une réponse de lui-même pendant tout le `HTTP_TIMEOUT` (8s) — DoS trivial
  à répéter (une requête suffit à immobiliser le serveur 8s). Corrigé avec
  un garde `est_auto_reference()` (compare l'hôte cible au domaine local
  via `actor::split_url`) avant tout `fetch_actor`/`fetch_public_key`.
- **`activitypub/storage.rs` — incohérence sous SQLite `BUSY`** (confiance
  moyenne, corrigé par prudence) : aucun `busy_timeout` n'était configuré,
  alors que chaque verbe AP ouvre sa propre connexion sur le même fichier
  (voulu, pour la concurrence serveur/appelant). Sous contention réelle,
  `add_follower` pouvait réussir puis `add_inbox_item` échouer
  immédiatement (`SQLITE_BUSY` par défaut = échec sans attente) → abonné
  enregistré mais `Accept` jamais construit ni livré, pair distant voyant
  un 500 confus. Corrigé avec `conn.busy_timeout(5s)` (laisse SQLite
  réessayer au lieu d'échouer tout de suite).
- Tests : 3 nouveaux tests unitaires (`est_auto_reference`, y compris
  insensibilité à la casse du domaine). **212 tests Rust verts.**

### Chasse aux bugs — cœur du langage, builtins restants, Fari-Navigator (2026-07-19, Fari 2.23.3)
Suite immédiate de la chasse précédente, sur demande explicite d'Adam
(« continue à chercher tous les autres bugs »). Trois agents en parallèle
sur les dernières zones non auditées : `parser.rs`/`ast.rs`/`error.rs`,
les builtins restants (`math.rs`/`methods.rs`/`system.rs`/`text.rs`/
`value.rs`), et `navigator.rs` (Fari-Navigator — maintenance/bugs
uniquement, statut « complet » inchangé, aucune extension). **9 bugs réels
trouvés et corrigés**, la plupart vérifiés en exécutant réellement le
binaire (pas juste supposés depuis la lecture du code) :

**Panics Rust (plantent tout le processus, contrairement à une `FariError`
propre catchable par `assaier/si damno`)** — racine commune : des fonctions
de découpage/troncature clampaient chaque borne indépendamment contre la
longueur, sans jamais vérifier que `début <= fin` avant de trancher :
- `l.pop(i)`/`l.depiler(i)` : indice hors limites → panique (`methods.rs`).
  Corrigé : erreur Fari claire si l'indice est hors limites.
- `l.sous_liste(a, b)`/`l.slice(a, b)` avec `a > b` (ex. `sous_liste(8, 3)`)
  → panique. Corrigé : bornes réordonnées, renvoie une liste vide.
- `.sous_chaine(a, b)` (méthode **et** fonction libre dans `text.rs`, code
  dupliqué avec le même défaut) avec `a > b` → panique. Corrigé aux deux
  endroits.
- `fibonacci_liste(n)` avec `n` négatif → panique (magnitude `usize` qui
  déborde). Corrigé : borné à 0.
- `texte * n` (opérateur, `value.rs`) avec `n` négatif → panique
  (« capacity overflow »). Incohérence trouvée avec `.repeter()`
  (`methods.rs`), qui bornait déjà correctement — l'opérateur, lui, ne le
  faisait pas. Corrigé pour matcher.
- `bit_gauche`/`bit_droite`/`bit_mettre`/`bit_effacer`/`bit_teste`/
  `bit_inverser` avec une position hors `0..64` : panique en debug, résultat
  silencieusement faux en release (masquage modulo 64). Corrigé avec
  `rem_euclid(64)`.

**`parser.rs` — deux bugs de fond** :
- `x < -5` (comparaison avec un négatif à droite) faisait planter le
  parsing (« Expression non reconnue ») : un garde-fou destiné à distinguer
  `x < -5` d'un `<-` collé faisait `.trim()` sur le texte à droite *avant*
  de tester s'il commence par `-`, effaçant justement l'espace qui sert de
  signal distinctif. Corrigé en testant le texte non tronqué.
- Le littéral `-9223372036854775808` (`i64::MIN`) se convertissait
  silencieusement en `Float` (perte de type) : sa magnitude positive dépasse
  `i64::MAX`, donc l'ancienne approche (« parser la magnitude puis nier »)
  échouait toujours pour cette valeur précise. Corrigé en tentant d'abord
  le parse du littéral complet signe inclus.

**`navigator.rs` (Fari-Navigator) — trois bugs** :
- ⚠️ **Le plus sérieux** : tout script utilisant le navigateur sans appeler
  `navigateur_fermer()` explicitement (présenté comme optionnel par la doc)
  faisait planter **le processus entier** au tear-down des thread-locals à
  la sortie de `main()` (accès à une TLS déjà détruite → SIGABRT, code de
  sortie 134) — y compris quand le script avait **réussi**, ce qui
  corromprait silencieusement `$?` pour tout pipeline/CI qui teste le code
  de sortie. Corrigé en fermant explicitement la session par du code normal
  (pas via le tear-down TLS) avant que `main()` ne retourne, sur les trois
  chemins de sortie (fin de script normale, `sortir()`/`quitter()`, sortie
  du REPL). **Vérifié en conditions réelles** : script sans
  `navigateur_fermer()` → exit 0 (au lieu de 134).
- Interception réseau (`bloquer`/`rediriger`/`substituer`/`reseau_ecouter`)
  figée sur le premier onglet où elle a été installée : un booléen de
  session (`intercept_on`) alors que l'interception CDP est strictement par
  onglet. Après `onglet_nouveau()`/changement d'onglet, l'interception
  semblait réussir (`vrai` renvoyé) mais restait silencieusement inactive
  sur le nouvel onglet actif. Corrigé : `intercept_on` devient un ensemble
  des `target_id` (CDP) déjà équipés, réinstalle l'interception sur
  l'onglet actif si nécessaire.
- Fuite d'écouteur d'événements si `capturer_flux` (enregistrement vidéo)
  échoue à démarrer le screencast après avoir déjà posé son écouteur :
  l'écouteur restait attaché à l'onglet indéfiniment. Corrigé : retiré
  explicitement avant de propager l'erreur.
- Tests : 16 nouveaux tests unitaires sur la logique pure des corrections
  de panics/parsing (aucun test unitaire ajouté pour `navigator.rs` — pas
  testable sans navigateur réel, cohérent avec le reste du fichier ; les
  trois bugs restent vérifiés soit en conditions réelles soit par lecture
  attentive croisée avec l'agent). **228 tests Rust verts.**
- ⚠️ Leçon confirmée une troisième fois : le pattern « bornes non vérifiées
  l'une par rapport à l'autre avant un slicing » et « état partagé qui
  reste incohérent après une erreur mi-chemin » sont les deux angles morts
  les plus productifs de ce projet — aucun des 9 bugs n'était détecté par
  les 212 tests précédents.

### Reste à faire (idées, ordre libre)
- Bugs de design mineurs à préciser au fil de l'eau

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
- Chromium : `FARI_NAVIGATOR_CHROME` (défaut `/usr/bin/chromium`, ou `auto` pour
  télécharger un Chromium-for-Testing — pur Rust, sans Node, ~150 Mo en cache),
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
`stockage(cle)`/`stockage_mettre(cle, val)`. Défilement : `desfila(x, y)`/`desfila_vers(sel)`.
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
Backend CDP fonctionnel, **vérifié de bout en bout en live** : verbes de page +
onglets multiples + sucre bareword + `atende` sélecteur dynamique + timeout +
capture PNG/JPEG (viewport et **pleine page**) + `escriu` avec effacement +
upload (`depausa`) + JS arbitraire (`executa`) + ressources réseau (`requetes`).
+ interception réseau CDP requêtes (`atende_requete`) **et corps de réponses**
(`atende_reponse` via `Network.getResponseBody`) + cookies + localStorage +
défilement + **export PDF paramétré** (`pdf` + dict format/marges/en-tête/pied) +
**géolocalisation & permissions** (`geolocaliser`/`permetre`) + **glisser-déposer
HTML5** (`glisser`) + **cadres** (`cadres` + exécution de JS same/cross-origin via
`cadre_executa`/`cadre_lit` + `cadre_visita` + `atende_cadre`, monde isolé CDP) +
**interception réseau modificatrice** (`bloquer`/`rediriger`/`substituer`) + **auth
HTTP** (`authentifier`) + **export HAR corrélé** (méthode/en-têtes/cookies de requête
+ minutages réels) + **émulation d'appareil** (presets nommés `emuler`)
+ **enregistrement de session** (`enregistrer`, streaming) **+ vidéo native** (`video`,
AVI/MP4/MOV MJPEG) **+ APNG animé** (`anime`) **+ diff visuel** (`diff`, codec PNG
pur Rust) **+ montage** (`montage`) **+ curseur visible/animé** (`curseur`/`curseur_trajet`)
**+ diff/surlignage/fantômes DOM** + **rapport HTML autonome** (`rapport`)
**+ complétude interaction/requêtes/attentes/navigation** (clavier, survol, formulaires,
`element_existe`/`compter_elements`/`visible`/`valeur`/`html`/`attribut(s)`/`textes`,
`atende_url`/`atende_texte`/`atende_absent`, `retour`/`avancer`/`recharger`, `dialogue`)
— **vérifiés en live**. HAR enrichi (cookies requête+réponse, minutages réels
`blocked`/`receive`, `serverIPAddress`/`connection`, `pages`). **Navigateur complet.**
142 tests verts (dont 83 navigator). Le
Chromium Debian 150 de ce conteneur Crostini crashe au démarrage → on utilise
`FARI_NAVIGATOR_CHROME=auto` (Chromium-for-Testing auto-téléchargé), qui marche
ici.

Fari 2.14 : échappement `{{`/`}}` dans les chaînes corrigé (`"{{litt}}"` → `{litt}`,
`"a {{b}} = {2+3}"` → `a {b} = 5`) — débloque aussi le JS à accolades dans `executa`.

### ✅ Navigateur COMPLET — verbes (vérifiés en live)
> Le Navigateur est une brique terminée. **Le projet, c'est le langage Fari** :
> les prochains chantiers portent sur le langage (voir plus bas), pas sur le navigateur.

1. **Export PDF (paramétré)** — `pdf(chemin[, options])` via `Tab::print_to_pdf`.
   `options` = `vrai` (paysage) ou dict `{paysage, format:"A4", marge, marge_haut/…,
   echelle, arriere_plan}` (marges en pouces ; A3/A4/A5/Letter/Legal/Tabloid).
   Arrière-plans inclus, headless requis. Vérifié : PDF `%PDF-1.4`.
2. **Géolocalisation + permissions** — `geolocaliser(lat, lng[, prec])` via
   `Emulation.setGeolocationOverride` ; `permetre(nom…)` via `Browser.grantPermissions`.
   **Découverte utile** : `Browser.grantPermissions` **passe très bien via
   `tab.call_method`** (session de page, mode flatten) — pas besoin d'accès
   browser-level. Vérifié : `navigator.geolocation.getCurrentPosition` de la page
   a renvoyé `48.8566,2.3522` après octroi + override.
3. **Glisser-déposer** — `glisser(source, cible)` : synthèse JS de la séquence
   `dragstart`/`dragenter`/`dragover`/`drop`/`dragend` avec `DataTransfer` partagé.
   Vérifié : le handler `drop` de la page a bien reçu la charge utile.
4. **Cadres** — `cadres()` liste les `<iframe>` (`{src, nom, id}`). Vérifié.
5. **JS dans un cadre précis** (le « rabbit-hole » annoncé, finalement franchi) —
   `cadre_executa(cadre, code)` + `cadre_lit(cadre, sous_sel)` + `atende_cadre(cadre,
   sous_sel[, ms])` : `DOM.describeNode` → frameId → `Page.createIsolatedWorld` (monde
   isolé partageant le DOM du cadre) → `Runtime.evaluate` (contextId, returnByValue).
   **Vérifié en live same-origin ET cross-origin** (hôte différent) : le monde isolé
   contourne la barrière same-origin qu'un accès `contentWindow` aurait imposée.
6. **Interception réseau modificatrice** — `bloquer(motif)` (Fetch `Fail`) /
   `rediriger(motif, url)` (`Continue` avec url) / `substituer(motif, corps[, type])`
   (`Fulfill` avec corps base64). Un **seul** intercepteur Fetch par session
   (`ensure_interception`) : journalise l'URL puis consulte la liste de règles
   (`Regle`), première qui matche gagne. Vérifié en live : réponse synthétique,
   requête avortée (`catch` côté page), redirection effective.
7. **En-têtes/pieds PDF** — clés `entete`/`pied` du dict d'options (gabarits HTML,
   classes CDP `.title`/`.pageNumber`/`.totalPages`…) → `display_header_footer`.
8. **Navigation ciblée dans un cadre** — `cadre_visita(cadre, url)` affecte le `src`
   de l'`<iframe>` depuis le parent (autorisé même cross-origin). Vérifié : A→B.
9. **Émulation d'appareil** — `emuler(appareil)` (presets nommés : iPhone 15/SE,
   iPad, Pixel, Galaxy, Bureau) **ou** `emuler(largeur, hauteur[, mobile[, echelle]])`
   via `Emulation.setDeviceMetricsOverride` (+ tactile + UA si mobile) ;
   `emuler_reinit()`. Vérifié : iPhone 15 → 393×852@3x, iPad → 820×1180, Galaxy → 360.
10. **HAR complet** — `har(chemin)` corrèle réponse ↔ requête par URL → méthode,
    en-têtes, **cookies (requête `Cookie` + réponse `responseReceivedExtraInfo`)**,
    **minutages réels** : `ResourceTiming` (dont **`blocked`** = 1er offset ≥ 0) +
    **phase `receive`** via `loadingFinished` (corrélé par requestId) ; regroupement
    **`pages`** + **`serverIPAddress`/`connection`** (via `responseReceived`). `time`
    = somme des phases (ssl exclu). Vérifié : `blocked`=2,9 ms, `receive`=103 ms (corps
    1,5 Mo), cookies des deux côtés, 2 pages, ip=127.0.0.1.
11. **Enregistrement (streaming)** — `enregistrer` et `anime` partagent `capturer_flux()`
    (callback par image) : `Page.startScreencast` + `add_event_listener` ; la boucle
    draine, **acquitte** (`ack_screencast`) et **écrit chaque image au fil de l'eau**
    (mémoire constante). Vérifié : 9 images écrites en streaming.
12. **Assemblage vidéo natif** — `video(dossier, sortie[, ips])` : `.avi` → AVI/MJPEG
    (RIFF), `.mp4`/`.mov` → **ISO-BMFF/MJPEG** (`ftyp/mdat/moov`…`stbl` gros-boutiste,
    piste `jpeg`) écrits à la main ; JPEG embarqués sans ré-encodage, dimensions au
    marqueur SOF. **H.264 volontairement écarté** (encodeur C ≠ pur Rust). Vérifié :
    `file` → « ISO Media, QuickTime » + 12/12 échantillons extraits = JPEG valides.
13. **Auth HTTP** — `authentifier(utilisateur, motdepasse)` : `enable_fetch(_, Some(true))`
    (la crate route `Fetch.authRequired` → `continueWithAuth`) + `tab.authenticate(...)`.
    Vérifié en live contre un serveur Basic-auth : 401 → « ACCES ACCORDE ».
14. **Presets d'appareils** (élargis + paysage) — iPhone 15/SE/Pro Max, iPad/Pro/Mini,
    Pixel, Galaxy, Nexus, Surface, Bureau ; suffixe « paysage » échange largeur↔hauteur.
    Vérifié : Pro Max → 430×932, iPad Pro → 1024×1366, iPhone 15 paysage → 852×393.
15. **APNG animé** — `anime(sortie, duree_ms[, max_largeur[, ips]])` : capture PNG puis
    assemble un APNG **sans ré-encodage** (crc32 maison + chunks `acTL`/`fcTL`/`fdAT`,
    séquences consécutives, 1re image en `IDAT` puis `fdAT`). Vérifié : 13 images, CRC
    et séquences valides. **WebP animé écarté** (encodeur VP8 C). **Audio impossible**
    (screencast muet ; capture d'onglet = API d'extension hors CDP, pas de périph. audio).
16. **Diff visuel** — `diff(image_a, image_b[, options])` : **codec PNG pur Rust**
    (décodage inflate via `flate2` + défiltrage None/Sub/Up/Average/Paeth ; encodage
    deflate + filtre None). `options` dict : **`tolerance`** (écart par canal) +
    **`ignorer`** (zones `[x,y,l,h]` masquées, bleues dans la sortie). Renvoie aussi
    `ignores`. Vérifié : tolérance 10 sur écart de 5 → 0 diff ; demi-masque → pile
    576000 ignorés/différents ; identiques → 0,0 % (décodeur correct).
17. **Curseur visible** — `curseur(x, y)` ou `curseur(selecteur)` : injecte/déplace un
    marqueur `#__fari_curseur` (div fixe rouge, `CURSEUR_JS` idempotent) visible dans
    captures/enregistrements ; `curseur_cacher()`. Vérifié : `left=100px`, déplacement
    détecté par `diff`.
18. **Montage vidéo (coupe/concat/hold)** — `montage(sortie, sources[, ips])` : `sources`
    = dossiers ou `[dossier, debut, fin, repeter]` (plage base-1 ; `repeter` répète chaque
    image → **hold/pause/ralenti**) ; helpers `frames_dossier`/`ecrire_video` partagés.
    Vérifié : concat 12+3 = 15 (MP4), coupe 4..8 = 5 (AVI), hold ×5 = 5. **Fondus écartés**
    (mélange de pixels JPEG = codec JPEG, hors « pur Rust »).
19. **Curseur animé scénarisé** — `curseur_trajet(etapes, dossier[, images_segment])` :
    étapes `[x,y]`/sélecteurs ou dict `{point|selecteur, pause, clic}` ; pauses + clics
    (anneau `__fariClic`). **Scénarios importables** via `lire_json` (vérifié : 15 images).
20. **DOM : diff / surlignage / fantômes** — `dom_structure` (empreinte) + `dom_diff`
    (multi-ensemble) + `dom_surligner(avant)` (contoure les apparus) + `dom_instantane`
    (positionnel `{cle,x,y,l,h}`) + `dom_fantomes(instantane_avant)` (marqueurs pointillés
    à l'ancienne place des **retirés**) + `dom_effacer_marques`. Vérifié : ajout détecté +
    surligné ; retrait d'un `<div id=b>` → 1 fantôme au bon endroit.
21. **Rapport HTML autonome** — `rapport(sortie, avant, apres[, options])` : compare deux
    captures PNG (helper `comparer_png` partagé avec `diff`), encode tout en **base64**
    (aucune ressource externe), et liste les changements DOM si `dom_avant`/`dom_apres`
    fournis. Vérifié : 3 images embarquées, `ajout 1:p#nouveau`, 0 URL externe.
22. **Complétude (passage final)** — interaction (`survoler`/`focaliser`/`selectionner`/
    `cocher`/`soumettre`/`touche`/`taper`), navigation (`retour`/`avancer`/`recharger`),
    requêtes (`element_existe`/`compter_elements`/`visible`/`valeur`/`html`/`attribut(s)`/
    `textes`, helper `eval_json` + gabarits `js_expr`), attentes (`atende_url`/
    `atende_texte`/`atende_absent`, poll `attendre_js`), `dialogue`. Vérifié en live sur
    un formulaire + navigation multi-pages. **⚠ Collisions** évitées : `existe`/`compter`/
    `choisir` existent déjà (io/text/algo) → verbes navigateur nommés `element_existe`/
    `compter_elements`/`selectionner`.

**Comment reprendre concrètement (si un jour on retouche le navigateur) :**
- Verbes dans `src/builtins/navigator.rs` ; dispatch dans `src/builtins/mod.rs` ;
  bareword (verbes d'action) dans `parser.rs` `parse_stmt` (liste `for kw in &[...]`) ;
  tests dans `tests/navigator.rs` (pattern `assert_reconnu` avec `NO_CHROME`).
- Appels CDP hors API haut-niveau : `tab.call_method(Module::Methode {…})` avec
  `use headless_chrome::protocol::cdp::{Emulation, Browser::{GrantPermissions, PermissionType}}`
  (structs générées dans `target/*/build/headless_chrome-*/out/protocol.rs`).
- Build : `cargo build --release` (~4 min, LTO). 142 tests actuellement.
- **Test live** : `FARI_NAVIGATOR_CHROME=auto FARI_NAVIGATOR_HEADLESS=1 ./target/release/fari script.fari`
  (Chromium en cache `~/.local/share/headless-chrome/`). Pour le réseau/géoloc :
  `python3 -m http.server 8899 --bind 127.0.0.1` (fetch/cookies/geoloc exigent
  http(s) ou localhost — contexte sécurisé).
- ⚠ Éviter `pkill -f chrom*`/`http.server` (le motif matche le shell → SIGTERM) :
  tuer par PID explicite. Toujours `navigateur_fermer()` en fin de script.

### Retour au cœur du projet : le LANGAGE Fari
Le Navigateur est **complet** ; on arrête de l'étendre. Le projet, c'est le *langage*.
Avancées langage récentes (2026-07-12/13) :
- **Perf interpréteur** : ~**2,0×** au total (bench 1M : 608→304 ms) via FxHash pour
  les portées + `set` sans réallocation + **réutilisation de la table de portée dans
  les boucles** (`clear_top` au lieu de push/pop qui allouait une HashMap par tour).
  N.B. : dépasse même la version pré-`Arc/Mutex` (346 ms) — le gain absorbe le surcoût
  des verrous. (Slots de variables statiques : écartés — trop risqués vu les closures
  par nom / REPL / `global` / instantanés d'env pour threads & modules.)
- **Concurrence / threads** : FAIT (vrais threads, mémoire partagée `Arc/Mutex` — voir
  section « Concurrence » plus haut).

Avancées langage : **modules / espaces de noms** — FAIT (2026-07-13) : `querre "m"
comme M` (namespace `M.f`/`M.x`, module = instance « module », récursion mutuelle
via injection du namespace à l'appel) ; `querre a, b de "m"` (sélectif). Classes
d'un module restent globales (limite documentée). `tests/modules.rs` (5).

Pistes côté langage (à prioriser avec Adam) :
- ~~Wart `savir nom(x): expr` sans retour implicite~~ → **corrigé** : les fonctions
  nommées inline retournent maintenant l'expression comme les lambdas (les vraies
  instructions — dist, si, affectation — restent inchangées).
- Système de types optionnel / annotations, meilleurs messages d'erreur.
- Perf : bytecode (VM) si on veut aller plus loin — les slots statiques ont été
  écartés (risque élevé vs gain incrémental), la réutilisation de portée a suffi (2,0×).
- Bibliothèque standard : compléter algo/texte/math/dates, cohérence des noms.
- Le navigateur ne reçoit plus que de la **maintenance** (corrections), pas de features.

### Invocation recommandée pour les sessions Claude Code
`read Fari.md then let's work`
