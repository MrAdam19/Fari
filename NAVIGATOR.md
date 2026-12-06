# Fari-Navigator — pilotage de navigateur (pur Rust, CDP)

> **Statut : complet.** Le Navigateur est une **brique** de Fari (le projet, c'est
> le *langage* Fari) et couvre désormais tout le cycle d'automatisation web.
> Les évolutions ultérieures relèvent du langage, pas du navigateur.

Permet à Fari de piloter un **vrai navigateur** (moteur Blink) sans Electron,
sans Node et sans programme JavaScript. Fari lance le **Chromium système** et le
contrôle directement via le **Chrome DevTools Protocol** (crate `headless_chrome`).

```
  Fari (Rust) ──CDP/WebSocket──► Chromium (Blink) ──► page web réelle
```

Navigation, clics et saisies utilisent les commandes CDP **natives** ; seules la
lecture/écriture de contenu DOM passent par un court fragment JS *comme donnée*
(inévitable : l'API DOM est en JavaScript). Il n'y a **aucun** codebase JS à
maintenir.

## Pré-requis

Un Chromium/Chrome installé, **ou** `FARI_NAVIGATOR_CHROME=auto` pour laisser
Fari télécharger lui-même un Chromium (révision figée 1095492 ; HTTPS et
décompression en Rust ; ~160 Mo au premier usage, mis en cache dans
`~/.local/share/headless-chrome/` et réutilisé). Utile quand le Chromium
système est absent ou cassé (ex. le Chromium Debian de certains conteneurs
Crostini). Téléchargement disponible sous Linux x86_64 ; ailleurs, indiquer
le chemin d'un Chromium dans `FARI_NAVIGATOR_CHROME`.

| Variable                  | Rôle                                              | Défaut              |
|---------------------------|---------------------------------------------------|---------------------|
| `FARI_NAVIGATOR_CHROME`   | Chemin du binaire, ou `auto` (télécharge Chromium)| `/usr/bin/chromium` |
| `FARI_NAVIGATOR_HEADLESS` | `0` → fenêtre visible                             | (sans fenêtre)      |

Le navigateur est lancé **paresseusement** au premier verbe et reste ouvert
jusqu'à `navigateur_fermer()` (ou la fin du programme).

## Verbes Fari (builtins)

| Fari                         | Action                                              | Renvoie            |
|------------------------------|-----------------------------------------------------|--------------------|
| `visita(url)`                | Navigue vers l'URL et attend le chargement          | URL finale         |
| `atende(quoi[, ms])`         | `"cargament"` → fin de chargement ; sinon attend le sélecteur CSS (délai `ms`, défaut 10 000 ; lève si dépassé) | `vrai` |
| `lit(quoi)`                  | `"titre"`, `"url"`, `"texte"`, ou sélecteur CSS     | texte (ou `nul`)   |
| `clic(selecteur)`            | Clique (événement natif) le premier élément          | `vrai`             |
| `escriu(selecteur, texte)`   | Efface puis renseigne un champ (setter natif, compatible React/Vue) + événements | `vrai` |
| `survoler(sel)` / `focaliser(sel)` | Survol souris / focus d'un élément | `vrai` |
| `selectionner(sel, valeur)` / `cocher(sel[, etat])` / `soumettre(sel)` | Choisir une option, (dé)cocher, soumettre un formulaire | `vrai` |
| `touche(nom[, sel])` / `taper(texte)` | Presser une touche (« Enter », « Tab »…) / taper au clavier (élément focalisé) | `vrai` |
| `retour()` / `avancer()` / `recharger([ignorer_cache])` | Historique : précédent / suivant / recharger | URL |
| `element_existe(sel)` / `compter_elements(sel)` / `visible(sel)` | Présence / nombre / visibilité | bool·entier |
| `valeur(sel)` / `html(sel)` / `attribut(sel, nom)` / `attributs(sel)` / `textes(sel)` | Valeur de champ, `outerHTML`, un attribut, tous les attributs (dict), tous les textes (liste) | valeur |
| `atende_url(motif[, ms])` / `atende_texte(texte[, ms])` / `atende_absent(sel[, ms])` | Attend l'URL / un texte / la disparition d'un sélecteur | `vrai` (ou lève) |
| `dialogue(action[, texte])` | Répond à un dialogue JS (`alert`/`confirm`/`prompt`) : accepter/rejeter | `vrai` |
| `captura(chemin[, pleine])`  | Capture d'écran → fichier (PNG/JPEG selon l'extension) ; `pleine` vrai → toute la page | chemin écrit |
| `depausa(selecteur, chemin…)`| Dépose un ou plusieurs fichiers dans un `<input type="file">` | `vrai`     |
| `executa(code)`              | Évalue une **expression** JS et renvoie sa valeur (JSON) | valeur (ou `nul`) |
| `requetes([filtre])`         | URL des ressources chargées (Resource Timing), filtrées par sous-chaîne | liste |
| `navigateur_fermer()`        | Ferme tous les onglets et le navigateur              | `nul`              |

> **`executa` et les accolades** : la chaîne passée à `executa` est un littéral
> Fari, où `{…}` déclenche l'interpolation. Pour du JS avec accolades, **doublez-les**
> (`{{` → `{`, `}}` → `}`) : `executa("({{a:1}})")`, `executa("[1].map(x=>{{return x;}})")`.
> `requetes` n'est peuplé que pour les origines `http(s)` (le Resource Timing ignore `file://`).

Onglets multiples (forme fonction) :

| Fari                     | Action                                            | Renvoie              |
|--------------------------|---------------------------------------------------|----------------------|
| `onglet_nouveau([url])`  | Ouvre un onglet (et y navigue), le rend actif     | numéro (base-1)      |
| `onglet(n)`              | Bascule sur l'onglet n (base-1)                   | `vrai`               |
| `onglets()`              | Nombre d'onglets ouverts                          | entier               |
| `onglet_fermer()`        | Ferme l'onglet actif                              | onglets restants     |

Réseau, cookies, stockage, défilement (forme fonction) :

| Fari                           | Action                                                        | Renvoie          |
|--------------------------------|---------------------------------------------------------------|------------------|
| `reseau_ecouter()`             | Démarre la capture des requêtes (interception CDP Fetch)      | `vrai`           |
| `atende_requete(motif[, ms])`  | Attend une requête dont l'URL contient `motif` (après écoute) | URL (ou lève)    |
| `bloquer(motif)`               | **Avorte** toute requête dont l'URL contient `motif`         | `vrai`           |
| `rediriger(motif, url)`        | **Redirige** toute requête dont l'URL contient `motif` vers `url` | `vrai`      |
| `substituer(motif, corps[, type])` | **Répond** directement (corps synthétique, type MIME défaut `text/html`) aux requêtes dont l'URL contient `motif` | `vrai` |
| `authentifier(utilisateur, motdepasse)` | Fournit des identifiants aux défis d'**auth HTTP** Basic/Digest (`Fetch.authRequired`) | `vrai` |
| `reponse_ecouter([motif])`     | Capture les **réponses** (url, statut, type, corps) via `Network.getResponseBody` | `vrai` |
| `atende_reponse(motif[, ms])`  | Attend une réponse dont l'URL contient `motif`               | dict `{url, statut, type, corps, base64, entetes}` |
| `reponses([filtre])`           | Réponses capturées (dicts), filtrées                        | liste            |
| `cookies()`                    | Liste des cookies (`{nom, valor, domeni}`)                    | liste            |
| `cookie(nom)`                  | Valeur d'un cookie                                            | texte (ou `nul`) |
| `cookie_mettre(nom, valor)`    | Définit un cookie sur l'URL courante                          | `vrai`           |
| `stockage(cle)`                | Lit `localStorage[cle]`                                       | texte (ou `nul`) |
| `stockage_mettre(cle, valor)`  | Écrit `localStorage[cle]`                                     | `vrai`           |
| `desfila(x, y)`                | Fait défiler la fenêtre jusqu'à (x, y)                        | `vrai`           |
| `desfila_vers(selecteur)`      | Fait défiler jusqu'à l'élément (`scrollIntoView`)            | `vrai`           |

PDF, géolocalisation, permissions, glisser-déposer, cadres :

| Fari                            | Action                                                                 | Renvoie          |
|---------------------------------|------------------------------------------------------------------------|------------------|
| `pdf(chemin[, options])`        | Imprime la page en PDF (`Page.printToPDF`, arrière-plans inclus). `options` : `vrai` (paysage) ou un dict `{paysage, format:"A4", marge:0.4, marge_haut/bas/gauche/droite, echelle, arriere_plan, entete, pied}` (marges en pouces ; formats A3/A4/A5/Letter/Legal/Tabloid ; `entete`/`pied` = gabarits HTML avec classes `.title`/`.url`/`.pageNumber`/`.totalPages`/`.date`). **Mode sans fenêtre requis** | chemin écrit |
| `emuler(appareil)` ou `emuler(largeur, hauteur[, mobile[, echelle]])` | Émule un appareil (`Emulation.setDeviceMetricsOverride`). Preset nommé (« iPhone 15 », « iPhone SE », « iPad », « Pixel », « Galaxy », « Bureau ») ou dimensions manuelles ; `mobile` → tactile + user-agent mobile | `vrai` |
| `emuler_reinit()`               | Annule l'émulation d'appareil                                         | `vrai`           |
| `har(chemin)`                   | Écrit le trafic capturé en **HAR 1.2** (importable DevTools). Corrèle réponse↔requête → méthode, en-têtes, **cookies (requête ET réponse)**, **minutages réels** (`ResourceTiming` + `receive`), **`serverIPAddress`/`connection`** et regroupement **`pages`** | chemin écrit |
| `enregistrer(dossier, duree_ms[, max_largeur])` | Enregistre la session : flux d'images (`Page.startScreencast`, JPEG) écrit **au fil de l'eau** → `dossier/frame_NNNNN.jpg` (mémoire constante, longs enregistrements) | nb d'images |
| `video(dossier, sortie[, ips])` | Assemble les `frame_*.jpg` en vidéo **pur Rust sans ré-encodage** : `.avi` → AVI/MJPEG, `.mp4`/`.mov` → ISO-BMFF/MJPEG (défaut 12 ips) | chemin écrit |
| `montage(sortie, sources[, ips])` | **Coupe/concatène** : `sources` = liste de dossiers ou `[dossier, debut, fin[, repeter]]` (plage base-1 ; `repeter` = **hold/pause/ralenti**) | chemin écrit |
| `anime(sortie, duree_ms[, max_largeur[, ips]])` | Enregistre la session en **APNG animé** (chirurgie de chunks PNG, pur Rust, sans ré-encodage ; défaut 10 ips) | chemin écrit |
| `diff(image_a, image_b[, options])` | Compare deux captures **PNG** pixel à pixel (codec PNG pur Rust) → dict `{largeur, hauteur, differents, ignores, total, pourcentage}`. `options` = chemin `sortie` ou dict `{sortie, tolerance, ignorer:[[x,y,l,h]…]}` (tolérance par canal, zones masquées) ; `sortie` → PNG (écarts rouges, zones ignorées bleues) | dict |
| `curseur(x, y)` / `curseur(selecteur)` | Affiche un marqueur de curseur (rouge) à une position/élément, visible dans les captures et enregistrements ; `curseur_cacher()` le retire | `vrai` |
| `curseur_trajet(etapes, dossier[, images_segment])` | Anime le curseur le long d'un trajet **scénarisé** (`[x,y]`/sélecteurs ou dict `{point\|selecteur, pause, clic}`) et capture les images → `dossier/frame_NNNNN.jpg` | nb d'images |
| `dom_structure([selecteur])` | Empreinte structurelle de l'arbre DOM (`"profondeur:balise#id.classes"`, ordre document). Sérialisable via `ecrire_json` | liste |
| `dom_diff(structure_a, structure_b)` | Compare deux empreintes `dom_structure` → `{ajouts, retraits, identique}` (opération pure) | dict |
| `dom_surligner(empreinte_avant[, couleur])` | Surligne **dans la page** (contour) les éléments apparus depuis `empreinte_avant` | nb surlignés |
| `dom_instantane([selecteur])` | Instantané **positionnel** : dicts `{cle, x, y, l, h}` (descripteur + rectangle) | liste |
| `dom_fantomes(instantane_avant[, couleur])` | Dessine des **marqueurs fantômes** (pointillés) à l'ancienne place des éléments **retirés** | nb fantômes |
| `dom_effacer_marques()` | Retire fantômes et contours de surlignage | `vrai` |
| `rapport(sortie, avant, apres[, options])` | **Rapport HTML autonome** (images base64, diff, DOM) comparant deux captures PNG ; `options` = `{tolerance, ignorer, dom_avant, dom_apres, titre}` | chemin écrit |
| `emuler(appareil)` presets      | iPhone 15 / SE / Pro Max, iPad / Pro / Mini, Pixel, Galaxy, Nexus, Surface, Bureau ; suffixe « paysage » → orientation horizontale | `vrai` |
| `permetre(nom[, nom2…])`        | Accorde des permissions (`Browser.grantPermissions`) : « geolocalisation », « camera », « micro », « notifications », « presse-papier », « midi », « capteurs » | `vrai` |
| `geolocaliser(lat, lng[, prec])`| Force la position renvoyée par l'API Geolocation (`Emulation.setGeolocationOverride`) ; `prec` en mètres (défaut 1) | `vrai` |
| `glisser(source, cible)`        | Synthétise un glisser-déposer HTML5 entre deux sélecteurs (séquence `dragstart`→`drop`→`dragend`, `DataTransfer` partagé) | `vrai` |
| `cadres()`                      | Liste les `<iframe>` de la page (`{src, nom, id}`)                     | liste            |
| `cadre_executa(cadre, code)`    | Évalue une **expression** JS dans le contexte d'un `<iframe>` (monde isolé `Page.createIsolatedWorld` + `Runtime.evaluate`) ; marche same-origin **et cross-origin** | valeur (ou `nul`) |
| `cadre_lit(cadre, sous_sel)`    | Texte d'un élément **à l'intérieur** d'un `<iframe>`                    | texte (ou `nul`) |
| `atende_cadre(cadre, sous_sel[, ms])` | Attend qu'un élément apparaisse dans un `<iframe>` (contenu asynchrone) | `vrai` (ou lève) |
| `cadre_visita(cadre, url)`      | Charge `url` **dans** un `<iframe>` (affecte son `src`, même cross-origin) | `vrai` |

> **Géolocalisation** : accordez d'abord l'accès (`permetre("geolocalisation")`)
> puis fixez la position (`geolocaliser(lat, lng)`) ; l'API `navigator.geolocation`
> de la page renvoie alors ces coordonnées. Le contexte doit être sécurisé (HTTPS
> ou `localhost`), comme l'exige tout navigateur.

Toute erreur (Chromium injoignable, élément introuvable, délai dépassé…) est
levée comme un « Sagrament rompu » attrapable par `assaier / si damno`.

## Deux syntaxes

**Forme fonction** — composable, renvoie une valeur :

```fari
quet u <- visita("https://example.com")
atende("cargament")
dist("Titre : " + lit("titre"))
navigateur_fermer()
```

**Forme bareword** (façon Serments) — instruction impérative, un verbe suivi
d'arguments (chaîne guillemetée ou mot nu → chaîne) :

```fari
visita "https://example.com"
atende cargament
atende "#resultats"       # attend l'apparition d'un élément (contenu dynamique)
lit titre                 # verbe de requête : lit ET affiche « Example Domain »
clic "#lien"
escriu "#recherche" "Fari"
captura "capture.png"     # capture d'écran de la page
pdf "page.pdf"            # export PDF (mode sans fenêtre)
permetre geolocalisation  # accorde une permission
glisser "#source" "#cible" # glisser-déposer
```

Le bareword `lit` **affiche** le résultat (verbe de requête) ; les autres verbes
agissent en silence. Pour capturer une valeur, utiliser la forme fonction
(`quet t <- lit("titre")`). Un mot-clé reste utilisable comme variable dès qu'il
est suivi d'une flèche (`lit <- 5`) ou d'un opérateur (`lit + 1`).

## Implémentation

- `src/builtins/navigator.rs` — client CDP synchrone (`headless_chrome`),
  session (Browser + onglet) thread-local, lancée paresseusement.
- Aucune dépendance Electron/Node.

## État

Fonctionnel de bout en bout (Chromium réel), **vérifié en live** : verbes de
page, onglets multiples, observation réseau **et interception modificatrice**
(bloquer/rediriger/substituer), **auth HTTP** (`authentifier`), **export HAR
corrélé** (méthode/en-têtes/cookies de requête + minutages réels), **enregistrement
de session** (screencast) **et assemblage vidéo natif** (AVI/MJPEG pur Rust),
cookies, localStorage, défilement, upload, JS arbitraire, **export PDF paramétré**
(format/marges/en-tête/pied), **émulation d'appareil** (presets nommés / manuel),
géolocalisation + permissions, glisser-déposer HTML5, cadres (liste, exécution de
JS same/cross-origin, navigation ciblée, attente de contenu asynchrone).

Note vidéo : les sorties `.avi`/`.mp4`/`.mov` (MJPEG) et l'APNG embarquent les
images **sans ré-encodage**, pour rester pur Rust. Un vrai codec **H.264** (MP4)
ou **VP8** (WebP animé) exigerait un encodeur C (openh264/x264/libwebp), écarté
ici — réencoder via `ffmpeg` au besoin. La **capture audio** n'est pas possible :
`Page.startScreencast` est muet et le son d'onglet relève d'API d'extension
(`chrome.tabCapture`) hors CDP, sans périphérique audio en headless.

Note : les scénarios de curseur s'**importent depuis JSON** (`curseur_trajet(lire_json(
"scenario.json"), …)`) et s'exportent via `ecrire_json`. Les **fondus/crossfades** au
montage mélangeraient des pixels JPEG (codec JPEG, hors « pur Rust ») ; le montage
offre des **holds/pauses**.

Le Navigateur est considéré **complet** : navigation, interaction (clic, saisie,
clavier, survol, formulaires), requêtes d'état, attentes, historique, onglets,
réseau (observation + interception + HAR complet), auth, PDF, émulation,
enregistrement/montage vidéo, diff visuel et structurel, rapports. Toute évolution
future du projet porte sur **le langage Fari**, pas sur cette brique.
