# Changelog

Historique détaillé du développement de Fari, du plus récent au plus
ancien. Pour la référence du langage (syntaxe, architecture, build), voir
[`Fari.md`](Fari.md). Pour Fari-Navigator, voir [`NAVIGATOR.md`](NAVIGATOR.md).

## ⚠ Sécurité — versions 2.24.0 à 2.34.0

**Toutes les versions publiées avant la 2.35.0 sont touchées : mettez à jour.**
La mise à jour ne répare pas ce qui a déjà été chiffré ou enregistré.

- **`chiffrer_aes` et `dechiffrer_aes`, de la 2.24.0 à la 2.34.0**, n'utilisent
  pas AES, mais un simple « ou exclusif » (XOR) : la clef se retrouve avec une
  partie du texte, et une modification passe inaperçue.
- **`hacher_mdp(mdp)` et `cle_depuis_mdp(mdp)`, de la 2.24.0 à la 2.34.0**, font
  un seul SHA-256, trop rapide pour garder des mots de passe. **Avec un sel choisi,
  `hacher_mdp(mdp, sel)` a ce défaut dans toutes les versions, 2.35.0
  comprise** : il est gardé pour ne pas casser d'anciens programmes.
- **Mots de passe en octets, de la 2.24.0 à la 2.34.0** : `verifier_mdp` accepte
  n'importe quel autre de même longueur.
- **Empreintes et signatures d'octets, de la 2.24.0 à la 2.34.0** : `sha256`,
  `md5` et `hmac_signer` donnent le même résultat pour deux fichiers différents
  de même taille. Avec un texte, elles sont justes.
- **Contenu des octets perdu** : chiffrés, en base64, en JSON, en CSV, en YAML ou
  envoyés par `http_post` (de la 2.24.0 à la 2.34.0), écrits avec `ecrire`
  (jusqu'à la 2.31.0), enregistrés dans une base SQL (jusqu'à la 2.27.0).

Le tableau complet et ce qu'il faut faire :
[`Fari.md`, « Chiffrement et mots de passe »](Fari.md#chiffrement-et-mots-de-passe).

## 2.35.0 (2027-01-01) — Sécurité

Un vrai chiffrement, de vraies empreintes de mots de passe, et des octets qui
comptent partout pour leur contenu. Référence :
[`CHIFFREMENT.md`](CHIFFREMENT.md).

### Ce qui change un ancien programme

Essayé avec la 2.34.0 publiée et avec cette version : 80 des 84 exemples de la
2.34.0, lancés sans écran ni son, donnent les mêmes résultats, et 3 autres ne
diffèrent que par le hasard ou les mesures de temps. Le dernier attend un micro.

**Chiffrement**

- Les données chiffrées par une version d'avant se relisent avec
  `dechiffrer_aes_ancien`, et non plus avec `dechiffrer_aes`.
- `dechiffrer_aes` veut les octets de `chiffrer_aes` : enlevez
  `octets_vers_texte` autour des données, et autour du résultat quand c'est un
  texte.
- `chiffrer_aes` appelé une deuxième fois ne déchiffre plus : il chiffre deux
  fois.
- Le résultat est différent à chaque fois, et plus long de 35 octets (51 avec un
  mot de passe) : ne comparez pas deux résultats, et vérifiez la taille d'une
  colonne.
- Un mot de passe demande 19 Mio de mémoire et un peu de temps à chaque appel
  (0,06 s sur un Chromebook). Pour beaucoup de petites données, prenez une clef
  de `generer_clef_aes`.
- Une clef vide, `nul`, décimale, ou une liste, est refusée ; des octets doivent
  être 32.

**Mots de passe**

- L'empreinte de `hacher_mdp(mdp)` s'écrit autrement (97 caractères au lieu de
  101) ; un programme qui la découpe au premier « $ » est à revoir. Elle demande
  19 Mio et un peu de temps, comme `verifier_mdp`.
- **Une empreinte faite d'octets par une version d'avant n'accepte plus rien**,
  même le bon mot de passe : elle n'en contient que la longueur. Il faut un
  nouveau mot de passe ;
  [la page montre comment reconnaître ces empreintes](CHIFFREMENT.md#empreintes-faites-doctets).
  Celles faites d'un texte ne sont pas touchées.
- Un sel donné en octets est refusé : il devenait « Octets(16) », le même pour
  tous. Donnez un texte, ou pas de sel.

**Octets**

- Une empreinte ou une signature d'octets (`sha256`, `md5`, `hmac_signer`)
  enregistrée avec une version d'avant ne correspond plus. Refaites-la à partir
  du fichier d'origine.
- `base64_encoder`, `chiffrer_xor` et `dechiffrer_xor` donnent un autre résultat
  avec des octets : le vrai.
- `json_texte`, `ecrire_json`, `ecrire_csv`, `ecrire_yaml`, `config_sauvegarder`
  et `env_definir` s'arrêtent avec une erreur au lieu d'écrire « Octets(4) ».
  Passez par `base64_encoder`. Un outil d'`ia_agent` ou d'`ia_envoyer` qui rend
  des octets donne la même erreur.
- Une clef de dictionnaire faite d'octets s'écrit « Octets(2, 6162) » et non plus
  « Octets(2) » : retrouvez-la avec les octets, pas avec ce mot.

**Plusieurs ordinateurs** : mettez-les à jour ensemble. Les versions d'avant ne
lisent ni les nouvelles données chiffrées, ni les nouvelles empreintes de mots de
passe (`verifier_mdp` répond `faux`), et ne connaissent pas les nouveaux noms en
« clef ».

### Limites actuelles

- `hacher_mdp(mdp, sel)`, avec un sel choisi, reste un seul SHA-256.
- Octets donnés aux fonctions de texte, et six autres défauts trouvés pendant ce
  travail : [`Fari.md`](Fari.md#défauts-connus-pas-encore-corrigés).
- Les fonctions de chiffrement ne se compilent pas avec `fari compiler`.
- Fari n'est publié que pour Linux, x86-64 et ARM64.

### Ce qui n'a pas été vérifié

- **Aucun spécialiste de la sécurité n'a relu ce code.**
- Le chiffrement est essayé sur Linux (x86-64 et ARM64) et sur un Mac, pas sous
  Windows, où Fari lui-même ne se compile pas.
- Les versions 2.24.4 à 2.30.1 n'ont pas de programme publié. Après la sortie de
  la 2.35.0, elles ont été compilées et essayées sur Linux x86-64 : un petit
  programme a retrouvé chaque défaut du
  [tableau de `Fari.md`](Fari.md#chiffrement-et-mots-de-passe) dans les versions
  indiquées (pour les fonctions de texte, avec `majuscules` seulement). Le reste
  de ces versions n'a pas été essayé de nouveau. La 2.24.0, compilée elle aussi,
  et les six versions de la 2.30.2 à la 2.34.0 ont été essayées.

### Un vrai chiffrement AES

`chiffrer_aes` et `dechiffrer_aes` chiffrent maintenant vraiment, avec
AES-256-GCM. Référence : [`CHIFFREMENT.md`](CHIFFREMENT.md).

```
quet clef <- generer_clef_aes()
quet secret <- chiffrer_aes("été à Noël ☀", clef)
dist dechiffrer_aes(secret, clef)
```

- **Aller-retour exact** : un texte redevient un texte, des octets redeviennent
  des octets.
- **Une mauvaise clef, ou un seul bit modifié, donnent une erreur.**
- **Une clef ou un mot de passe** : une clef de `generer_clef_aes` (ou 32
  octets) sert telle quelle ; tout autre texte est un mot de passe, renforcé par
  Argon2id avec un sel au hasard.
- **`dechiffrer_aes_ancien(donnees, clef)`** relit les données de la 2.34.0 ou
  d'avant. `dechiffrer_aes` les refuse et indique cette fonction. Quand il ne
  reste que le mot « Octets(18) », en texte ou en octets, une erreur dit que les
  données sont perdues.
- **`base64_vers_octets(texte)`**, nouvelle : les octets exacts d'un base64,
  pour garder des données chiffrées dans du JSON ou un texte.
- **Octets** : `base64_encoder`, `chiffrer_xor` et `dechiffrer_xor` travaillent
  sur les octets qu'on leur donne. Avant, ils travaillaient sur le mot
  « Octets(7) », et `dechiffrer_xor` ne défaisait pas `chiffrer_xor`.

### Mots de passe : Argon2id

`hacher_mdp(mdp)` donne maintenant une empreinte Argon2id (19 Mio, 2 passes, le
minimum conseillé par l'OWASP), avec un sel au hasard rangé dedans. Référence :
[`CHIFFREMENT.md`](CHIFFREMENT.md#mots-de-passe-dun-programme).

```
quet empreinte <- hacher_mdp("girafe-cactus-lanterne-9")
dist verifier_mdp("girafe-cactus-lanterne-9", empreinte)
```

- **⚠ Avec un sel choisi et des textes, rien ne change** : `hacher_mdp(mdp, sel)` et
  `clef_depuis_mdp(mdp, sel)` gardent l'ancien SHA-256, pour que les programmes
  qui recalculent une empreinte retrouvent la même. **Elles ne conviennent pas
  pour garder des mots de passe.** Ne choisissez pas le sel.
- **`verifier_mdp`** lit les deux sortes d'empreintes, et celles qu'un autre
  programme a faites avec Argon2. Les anciennes se remplacent quand la personne
  se connecte ; la page montre comment.
- **Une empreinte fabriquée ne bloque pas la machine** : une empreinte Argon2
  dit elle-même combien de mémoire et de passes il faut pour la vérifier.
  `verifier_mdp` refuse, par une erreur, plus de 256 Mio, ou plus de 1 Gio pour
  la mémoire multipliée par les passes.
- **Corrigé** : `verifier_mdp` répondait toujours `faux` quand le sel choisi
  contenait un « $ ».
- **Corrigé** : un mot de passe donné en octets à `hacher_mdp` et à
  `verifier_mdp`, avec ou sans sel choisi, était pris pour le mot
  « Octets(8) » : n'importe quel autre de même longueur était accepté.

### Empreintes et signatures des octets

**Corrigé** : `sha256`, `md5` et `hmac_signer` calculent maintenant sur les
octets qu'on leur donne, ceux de `lire_octets` par exemple. Avant, elles
calculaient sur le mot « Octets(4) » : deux fichiers différents de même taille
avaient la même empreinte et la même signature.

```
dist sha256(lire_octets("photo.jpg"))      # comme sha256sum photo.jpg
```

Vérifié avec les valeurs officielles du NIST (SHA-256), de la RFC 1321 (MD5) et
de la RFC 4231 (HMAC-SHA-256). Pour un texte ou un nombre, rien ne change.

### Octets dans les ensembles et les dictionnaires

**Corrigé** : des octets différents mais de même taille étaient confondus dans un
ensemble, dans `unique` (`dedoublonner`) et comme clefs d'un dictionnaire : la
deuxième valeur remplaçait la première, ou disparaissait. Ils comptent
maintenant pour leur contenu, à l'intérieur d'une liste aussi. Cela vaut pour
`in` et `non in` sur un ensemble ou un dictionnaire, `frequences`,
`grouper_par`, `zip_dict`, `pivoter_dict`, `config_definir`, `config_obtenir` et
les nœuds des graphes.

```
dist longueur(ensemble([octets("chat"), octets("lion")]))     # 2, et non plus 1
```

Une telle clef s'écrit « Octets(4, 63686174) », avec tous les octets en
hexadécimal. `dist` affiche toujours des octets « Octets(4) », et les clefs
faites d'autres valeurs sont les mêmes.

### Octets écrits dans un texte : une erreur claire

**Corrigé** : `json_texte`, `ecrire_json`, `ecrire_csv`, `ecrire_yaml`,
`config_sauvegarder` et `env_definir` écrivaient « Octets(4) » à la place du
contenu, qui était perdu sans rien dire. Elles s'arrêtent maintenant avec une
erreur, qui dit où sont les octets et comment les convertir. Le fichier qui
existait déjà reste intact.

```
json_texte({"nom": "Léa", "photo": lire_octets("lea.jpg")})
# ✦ json_texte() : des octets ne s'écrivent pas dans un texte (Octets(48213), à ["photo"]).
#   Convertissez-les d'abord : base64_encoder(o) garde leur contenu exact ;
#   octets_vers_texte(o) convient si c'est du texte.
```

- **`http_post`** envoie des octets tels quels, avec le type donné en troisième
  argument (`http_post(url, lire_octets("lea.jpg"), "image/jpeg")`). Elle refuse
  une liste ou un dictionnaire qui en contient.
- **Un outil d'`ia_agent` ou d'`ia_envoyer`** qui rend des octets donne la même
  erreur.

### « clef » dans les noms

Fari écrit maintenant « clef » dans ses noms. **Les anciens noms en « cle »
restent acceptés partout et font la même chose** : aucun programme n'est à
changer.

| Nom principal | Ancien nom, toujours accepté |
|---|---|
| `d.clefs()` | `d.cles()` (et `d.keys()`) |
| `d.a_clef(k)` | `d.a_cle(k)` (et `contient`, `contains`) |
| `config_clefs(config)` | `config_cles(config)` |
| `clef_depuis_mdp(mdp, sel)` | `cle_depuis_mdp(mdp, sel)` (et `hacher_mdp`) |
| `generer_clef_aes()` | `generer_cle_aes()` |
| `rsa_generer_clefs()` | `rsa_generer_cles()` (les deux renvoient à `hmac_signer`) |
| `clef_de:` dans un texte musical | `cle_de:` (et `tonalite:`) |
| option `clef` d'une piste de musique | option `cle` ou `clé` |
| champ `clef` d'un widget de `gui_fenetre` | champ `cle` |

- **Compilation** : `clefs` et `a_clef` se compilent comme `cles` et `a_cle`,
  avec et sans runtime. Les fonctions de configuration et de chiffrement ne se
  compilent pas, sous aucun de leurs noms, comme avant.
- **Une fonction ou une classe à vous** qui utilise déjà un de ces nouveaux
  noms garde son sens.
- **Inchangés** : le champ `cle` de `dom_instantane`, le champ
  `cle_publique_pem` de `ap_acteur_creer` et `ap_acteur_info`, et les colonnes
  des bases ActivityPub. Des programmes, des fichiers et des bases existants
  les contiennent.
- **Messages** : `gui_fenetre` demande maintenant le champ 'clef', et la liste
  des options d'une piste donne `clef`.
- Un programme qui emploie les nouveaux noms ne marche pas avec Fari 2.34.0 ou
  plus ancien.

## 2.34.0 (2026-12-31) — Médecine, suite

Trente-neuf fonctions de plus, et deux nouvelles pages. **C'est un outil de
calcul et d'apprentissage, pas un outil de soin, et aucun spécialiste ne l'a
relu.** L'accueil est [`MEDECINE.md`](MEDECINE.md).

### Ce qui peut changer un ancien script

Essayé avec la 2.33.0 publiée et avec cette version : 75 des 76 exemples de la
2.33.0, lancés sans écran ni son, donnent les mêmes résultats avec les deux, au
hasard et aux mesures de temps près. Le dernier attend un micro.

- **`anova`** rend une clé de plus, `omega2`. Quand F n'existe pas, la raison
  écrite dans `indefinis` commence par « F et omega2 indéfinis », et non plus
  par « F indéfini ».
- Une fonction ou une variable à vous qui porte le nom d'une nouvelle fonction
  (`corriger_p`, `taille_effet`…) garde son sens.

### Limites actuelles

- **Médecine** : des nombres pour apprendre. Ni diagnostic, ni dose (y compris
  de rayonnement), ni conseil de traitement, ni risque d'une personne. Chaque
  fonction donne ses limites dans sa page.
- **Génétique des familles** : ni risque d'une personne, d'un enfant à naître ou
  d'une famille réelle, ni conseil génétique. `score_lod` dit seulement si deux
  gènes semblent voisins ; la page demande de ne pas étudier sa propre famille.
- **Héritabilité** : avec 20 paires de jumeaux de chaque sorte, l'intervalle à
  95 % contient la vraie valeur 92 à 93 fois sur 100 seulement.
- Les fonctions de médecine, comme tout le module science, ne se compilent
  pas avec `fari compiler`, qui les refuse : utiliser l'interpréteur ou
  `fari --empaqueter`.
- **Mac** : le programme `fari` n'est toujours pas publié pour macOS ; on sait
  seulement que son code s'y compile. Fari n'est publié que pour Linux, x86-64
  et ARM64.

### Ce qui n'a pas été vérifié

- **Aucun médecin, généticien, physicien ou statisticien n'a relu ces
  fonctions ni leurs pages.**
- Pour la plupart des articles, seuls la référence et le résumé ont été lus. La
  fin de chaque page dit ce qui l'a été en entier. Quelques articles anciens,
  comme celui de Kosambi (1943), sont repris à travers des cours.
- Trois nombres de cours ne sont pas ceux de Fari : une borne du cours de
  l'université du Wisconsin (0,37, Fari trouve 0,38 ; voir `GENETIQUE.md`), un
  LOD du cours du MIT (0,36, Fari trouve 0,378) et un exemple du cours de
  Carnegie Mellon, sans doute faux. Les pages ne reprennent pas les deux derniers.
- Les tests de médecine tournent sur Linux x86-64. Sur ARM64, Windows et Mac,
  la CI vérifie surtout la compilation native.
- Les figures ont été regardées dans des fichiers PNG, pas dans une fenêtre.

### Médecine

- **Médecine, figures** : `tracer_survie` (escalier de Kaplan-Meier, suivis
  arrêtés, sujets encore suivis sous l'axe), `tracer_roc`,
  `tracer_concordance` (Bland et Altman) et `tracer_foret` (graphique en
  forêt d'une synthèse d'études). Elles prennent les mêmes données que les
  fonctions de calcul et dessinent leurs nombres ; dans une fenêtre, ou dans
  un fichier PNG ou SVG. Voir [`BIOSTATISTIQUE.md`](BIOSTATISTIQUE.md#figures).
- **Médecine, comparaisons multiples et liens** : `comparer_deux_a_deux`
  (Tukey et Kramer, Games et Howell, Dunn), `corriger_p` (Holm, Bonferroni,
  Hochberg, Benjamini et Hochberg, Benjamini et Yekutieli),
  `test_correlation` (Pearson, Spearman, Kendall, avec p et intervalle) et
  `taille_effet` (d, g, delta de Glass, avec intervalle). `anova` donne en
  plus `omega2`.
- **Médecine, fiabilité des mesures** : `accord_juges` (kappa de Fleiss et
  alpha de Krippendorff, avis manquants acceptés, poids),
  `correlation_intraclasse` (accord, cohérence ou un facteur, avec l'erreur de
  mesure et le changement détectable) et `alpha_cronbach` (questionnaire,
  effet de chaque question).
- **Médecine, modèles, suite** : `regression_multiple` (une mesure selon
  plusieurs facteurs, avec leurs unités, l'inflation et l'influence de chaque
  sujet), `regression_poisson` (nombre de cas selon plusieurs facteurs,
  ajustement, dispersion), `verifier_cox` (l'effet change-t-il avec le temps ?
  concordance), et les risques concurrents : `incidence_cumulee` et
  `test_gray`.
- **Médecine, épidémiologie, suite** : `population_type` (OMS 2026 et 2001,
  Europe 2013 et 1976, Segi), `prevalence_corrigee` (d'après un test
  imparfait), `annees_vie_perdues` (jusqu'à une limite d'âge, ou selon la table
  de l'OMS), `biais_publication` (Egger, Begg, études ajoutées par symétrie) et
  `tracer_entonnoir`.
- **Médecine, physique de l'imagerie**, avec une nouvelle page,
  [`IMAGERIE.md`](IMAGERIE.md) : `attenuation_rayons_x` (dix matières, tableaux
  du NIST, de 10 keV à 1 MeV), `unites_hounsfield`, `frequence_larmor`,
  `signal_irm` (écho de spin, inversion, écho de gradient), `echo_ultrasons`,
  `reflexion_ultrasons` et `doppler_sang` (avec le repliement). Aucune dose de
  rayonnement.
- **Médecine, vaisseaux, muscle et œil** : `ecoulement_vaisseau` (Poiseuille,
  avec les limites franchies), `onde_pouls`, `force_muscle`,
  `force_vitesse_muscle` (équation de Hill), `tension_sarcomere` et
  `oeil_reduit` (image et flou ; ni verre, ni acuité).
- **Médecine, génétique des familles**, avec une nouvelle page,
  [`GENETIQUE.md`](GENETIQUE.md) : `score_lod` (phase connue ou non, plusieurs
  familles, intervalle), `distance_genetique` (Haldane et Kosambi),
  `desequilibre_liaison` (D, D′, r², depuis des haplotypes ou des génotypes),
  `heritabilite_jumeaux` et `heritabilite_parents`. Pour apprendre les lois de
  l'hérédité : ni risque d'une personne ou d'une famille, ni diagnostic, ni
  conseil génétique.
- **Exemple `exemples/biologie/mendel.fari`** : le gène porté par le X est
  montré avec la couleur des yeux de la drosophile (Morgan, 1910), et non plus
  avec une maladie humaine.

## 2.33.0 (2026-12-30) — Médecine

### Ce qui peut changer un ancien script

Essayé avec la 2.32.0 publiée et avec cette version. Les 50 exemples du dépôt
(hors médecine) qui tournent sans écran ni micro donnent les mêmes résultats
avec les deux, au hasard et aux mesures de temps près. Les premiers cas ne
touchent que les scripts qui appellent `ia_demander`, `ia_agent` ou
`ia_creer_agent`.

- **Modèle par défaut** : un script qui ne choisit pas de `modele` appelle
  maintenant Claude Opus 5.6 au lieu de Claude Opus 5. Les réponses, leur
  durée et leur coût peuvent changer. Pour garder l'ancien :
  `{"modele": "claude-opus-5"}`.
- **Conservation des données** : Anthropic exige pour Claude Opus 5.6 une
  conservation de 30 jours. Une organisation sans conservation (« zero data
  retention ») peut recevoir une erreur 400 : choisir alors un autre modèle.
- **`claude-opus-5-6` déjà choisi, sans `effort`** : l'effort envoyé est
  maintenant `high` ; avant, Fari n'envoyait rien et l'API appliquait
  `medium`. Pour l'ancien réglage : `{"effort": "moyen"}`.
- **Réponse coupée** : une réponse qui dépasse `max_jetons` est une erreur,
  et arrête le script si elle n'est pas dans un `assaier`. Avant, le script
  recevait un texte incomplet, ou vide, sans le savoir.
- **`max_jetons`** : 16000 par défaut au lieu de 4096. Une longue réponse
  n'est plus coupée aussi tôt, mais peut coûter plus cher.
- **Délai** : un appel sans réponse échoue après 10 minutes au lieu de 2. En
  session interactive, Ctrl+C n'agit qu'à la fin de l'appel, comme avant ;
  dans un script, il arrête tout de suite.
- **Lois de Poisson et du khi-deux** (tous les scripts) : les résultats
  changent, et deviennent justes, pour de très grands nombres seulement (voir
  « Corrigé » plus bas).
- **Exposants à trois chiffres** (tous) : le texte affiché change pour un
  nombre au-delà de 10¹²⁷ ou sous 10⁻¹²⁸, qui était mal écrit.

Les nouvelles fonctions ne remplacent pas celles d'un script : une fonction
ou une variable à vous qui s'appelle `incidence`, `compliance` ou `imc` garde
son sens.

### Limites actuelles

- **Médecine : pas un outil de soin.** Ni diagnostic, ni dose, ni seuil
  toxique, ni conseil de traitement. Les limites de chaque fonction sont sur
  sa page.
- Les fonctions de médecine, comme tout le module science, ne se compilent
  pas avec `fari compiler`, qui les refuse : utiliser l'interpréteur ou
  `fari --empaqueter`.
- **Mac** : le programme `fari` n'est pas publié pour macOS. On sait seulement
  que son code s'y compile ; il n'y a jamais été lancé par nos essais.
- Fari n'est publié que pour Linux, x86-64 et ARM64. Les limites de la
  compilation native sont celles de la 2.32.0.

### Ce qui n'a pas été vérifié

- Aucun médecin ni statisticien n'a relu le volet médecine. Les formules
  viennent de sources publiées, mais beaucoup d'articles d'origine n'ont pas
  été lus en entier : la fin de chaque page dit lesquels l'ont été.
- L'appel d'IA le plus long essayé dure 125 secondes (serveur local) : la
  limite de 10 minutes n'a pas été atteinte dans un essai.
- Les jeux, les fenêtres, le son, le micro et les manettes n'ont pas été
  essayés avec un vrai écran et de vrais appareils dans cette version.

### Médecine

Huitième volet du module science. Référence : [`MEDECINE.md`](MEDECINE.md),
exemples : [`exemples/medecine/`](exemples/medecine/). **C'est un outil de
calcul et d'apprentissage, pas un outil de soin** : des nombres, ni
diagnostic, ni dose, ni conseil, ni catégorie.
Cinquante-cinq fonctions, dont `test_khi2`, qui existait et accepte maintenant
un tableau.

- **Physiologie** : `pression_moyenne`, `debit_cardiaque`,
  `potentiel_membrane` (Goldman-Hodgkin-Katz, Nernst avec un seul ion ;
  K⁺, Na⁺, Cl⁻), `imc`. Les unités sont obligatoires ; des bornes larges
  attrapent les erreurs évidentes (`175 m` : « 175 cm ? »).
- **Épidémiologie** : `prevalence` (intervalle de Wilson), `incidence`
  (intervalle exact de Garwood), `comparer_risques` (différence de risques
  de Newcombe 1998, risque relatif de Katz, rapport de cotes de Woolf).
- **Biostatistique** : `performance_test` (sensibilité, spécificité,
  rapports de vraisemblance avec les intervalles de Simel),
  `valeurs_predictives`, `courbe_roc` (aire et intervalle de DeLong),
  `accord_kappa` (kappa de Cohen, simple ou pondéré), `concordance` (biais
  et limites de Bland et Altman), `test_mcnemar` (khi-deux et mi-p,
  différence de Newcombe pour données appariées). Une mesure manquante dans
  une série est une erreur : elle n'est jamais écartée en silence.
- **Comparer des groupes** : `test_fisher` (exact, avec la mi-p, tableaux
  2 × 2 ou plus grands), `test_mann_whitney` et `test_wilcoxon` (lois exactes
  même avec des ex æquo, décalage de Hodges et Lehmann et son intervalle),
  `anova` (classique et de Welch), `test_kruskal_wallis`. `test_khi2` accepte
  maintenant un **tableau** : test d'indépendance, avec le V de Cramér ; son
  emploi pour la conformité ne change pas. Les valeurs p sous 0,0001
  s'affichent en puissances de dix.
- **Survie** : `kaplan_meier` (courbe, bornes, médiane et son intervalle,
  survie à des durées choisies), `test_logrank` (deux groupes ou plus),
  `rapport_risques_instantanes`. Les durées censurées s'écrivent avec
  `{"temps": [...], "evenements": [vrai, faux, ...]}`.
- **Nombre de sujets** : `sujets_proportion`, `sujets_deux_proportions`
  (khi-deux, et Fisher par la formule corrigée), `sujets_deux_moyennes`
  (loi de Student décentrée, groupes ou paires), `sujets_deux_survies`
  (Schoenfeld ou Freedman). Avec l'option `sujets`, les mêmes fonctions
  rendent la puissance.
- **Populations** : `standardisation_directe` et `standardisation_indirecte`
  (taux ajustés sur l'âge, avec les intervalles de Fay et Feuer et de
  Garwood), `comparer_taux` (différence et rapport de deux taux, test
  exact), `mesures_impact` (parts attribuables et évitées, sujets par cas),
  `mantel_haenszel` (mesures communes à des strates, homogénéité),
  `table_mortalite` (table abrégée de Chiang, espérance de vie).
- **Respiration** : `air_alveolaire` (équation complète ou simple),
  `saturation_oxygene` (courbe de l'hémoglobine de Dash et al. 2016, selon le
  pH, le CO₂, la température et le 2,3-DPG), `contenu_oxygene`,
  `espace_mort` (Bohr et Enghoff), `shunt_pulmonaire`, `compliance`.
  Nouvelle unité de pression : `cmH2O`, le centimètre d'eau.
- **Circulation** : `ejection_coeur` (volume et fraction d'éjection),
  `debit_fick`, `resistance_vasculaire`, `tension_paroi` (loi de Laplace,
  paroi épaisse ou mince).
- **Rein et liquides** : `clairance`, `fraction_filtration`,
  `reabsorption_renale`, `echange_capillaire` (Starling, avec la correction
  de Levick et Michel), `pression_osmotique` (van 't Hoff, ou protéines du
  plasma), `ph_sang` (Henderson-Hasselbalch).
- **Cellule et énergie** : `influx_nerveux` (modèle de Hodgkin et Huxley),
  `constante_espace`, `quotient_respiratoire`, `depense_energie` (Weir).
- **Synthèse et modèles** : `meta_analyse` (DerSimonian et Laird, effet fixe,
  hétérogénéité, intervalle de prédiction ; tableaux d'effectifs, différences
  ou rapports déjà publiés), `regression_logistique`, `modele_cox` (Efron ou
  Breslow). Un coefficient infini est une erreur, dite clairement.
- **Documentation** : une page d'accueil et trois pages par thème,
  [`BIOSTATISTIQUE.md`](BIOSTATISTIQUE.md),
  [`EPIDEMIOLOGIE.md`](EPIDEMIOLOGIE.md) et
  [`PHYSIOLOGIE.md`](PHYSIOLOGIE.md) ; formule, source, unités et limites
  de chaque fonction.
- **Cases à zéro** : un groupe vide est une erreur ; une mesure qui n'existe
  pas vaut `nul`, avec la raison dans `indefinis`. Aucune correction de 0,5
  n'est ajoutée.
- Corrigé (mathématiques) : `poisson_repartition`, `khi2_repartition` et
  `khi2_quantile` s'arrêtaient de calculer trop tôt pour de très grands
  nombres. Le résultat était imprécis à partir d'une moyenne de Poisson de
  50 000 ou de 100 000 degrés de liberté, et faux au-delà du million :
  0,34 au lieu de 0,50 pour `khi2_repartition(2000000, 2000000)`.
- Corrigé (sciences) : un nombre au-delà de 10¹²⁷ ou sous 10⁻¹²⁸ était
  affiché avec un mauvais exposant (`1e200 m` donnait `1×10¹²⁷ m`). Le
  calcul était juste ; le défaut datait de la version 2.31.0. Les
  graduations logarithmiques des courbes avaient le même défaut. Et un
  résultat plus petit que 10⁻³⁰⁰ s'affiche au lieu de donner « indéfini ».

### Agents IA : Claude Opus 5.6 par défaut

- `ia_demander`, `ia_agent` et `ia_creer_agent` appellent Claude Opus 5.6
  (`claude-opus-5-6`) quand le script ne choisit pas de modèle, au lieu de
  Claude Opus 5. L'effort envoyé sans l'option `effort` reste `high` (l'API
  appliquerait `medium` à ce modèle). Pour garder l'ancien modèle :
  `{"modele": "claude-opus-5"}`, dont l'effort par défaut est déjà `high`.
- Ce modèle réfléchit toujours : l'option `reflexion` n'y change rien,
  `effort` règle la profondeur. La réflexion compte dans `max_jetons`.
- **`max_jetons` vaut 16000 par défaut** (avant : 4096), pour tous les
  modèles, et un appel peut durer 10 minutes (avant : 120 secondes). Seuls
  les jetons produits sont facturés, mais une longue réponse peut coûter
  plus cher qu'avant : `{"max_jetons": 4096}` rend l'ancienne limite. Les
  autres requêtes (ActivityPub, `http_get`…) gardent leur délai.
- **Une réponse coupée par `max_jetons` est maintenant une erreur** dans
  `ia_demander`, `ia_agent` et `ia_envoyer`. Avant, le script recevait un
  texte vide ou incomplet sans le savoir. Le message donne la limite, dit
  s'il y avait déjà un début de texte (qui n'est pas rendu) et demande
  d'augmenter `max_jetons` : « réponse coupée par max_jetons (16000) avant le
  moindre texte. La réflexion compte dans cette limite. Augmentez max_jetons
  dans les options de ia_demander. »
- Corrigé : un appel d'outil coupé par `max_jetons` restait dans
  l'historique d'un agent persistant sans son résultat, ce que l'API refuse
  à la requête suivante. La réponse coupée n'entre plus dans l'historique :
  l'agent reste utilisable après l'erreur.
- Anthropic exige pour ce modèle une conservation des données de 30 jours :
  une organisation sans conservation (« zero data retention ») peut recevoir
  une erreur 400.

### Compiler Fari sur un Mac

- Le programme `fari` ne se compilait pas sous macOS : des parties qui
  parlent au noyau Linux y étaient compilées aussi. **Les manettes, la sortie
  son et le micro directs (ALSA), les ports série et le choix X11 ou Wayland
  sont maintenant réservés à Linux.** Rien ne change sous Linux.
- Ailleurs, ouvrir un port série, une carte Arduino ou une sortie ALSA donne
  une erreur claire (« pas disponible sur ce système (macOS), seulement sous
  Linux »). Les listes (`manettes()`, `ports_serie()`) sont vides et
  `trouver_arduino()` vaut `nul` : un script qui passe alors à la version
  simulée marche encore. `manette_diagnostic()` donne la raison.
- **L'interpréteur n'est pas encore essayé sur un Mac**, seulement les
  programmes compilés par `fari compiler`. La CI vérifie sur macOS qu'il
  se compile (`cargo check --locked`), sans y lancer les tests.

## 2.32.0 (2026-12-28) — Compilation native

### Ce qui peut changer un ancien script

Chaque cas a été essayé avec la 2.31.1 publiée et avec cette version. Ceux
marqués « tous » touchent aussi les scripts sans annotation de type. Les
exemples du dépôt qui tournent sans écran ni micro donnent les mêmes
résultats avec les deux versions, au hasard et aux mesures de temps près.

- **Paramètre annoté** (`savir f(n: entier)`, `reel`, `bool`, `texte`) :
  c'est maintenant une variable typée. Un calcul entre deux `entier` typés,
  ou avec un nombre écrit en chiffres (`n + 1`, `2 ** n`), tient sur
  64 bits (« Dépassement : … » ; avant, il grandissait sans limite). Un
  argument plus grand est refusé. `n <- n / 2` ou `n <- "a"` dans la
  fonction est une erreur (avant, accepté). La valeur par défaut est
  vérifiée comme un argument. Pour garder l'ancien comportement : retirer
  l'annotation, ou écrire `nombre` au lieu d'`entier`.
- **Bloc sans `ci fine`** (tous) : erreur de syntaxe à la ligne de son
  en-tête. Avant, il avalait en silence la fin du fichier.
- **Déballage** (tous) : `quet a, b <- v` demande autant de valeurs que de
  noms. Avant, une valeur manquante devenait `nul`, une valeur en trop
  était ignorée.
- **Second `si damno`** dans un même `assaier` (tous) : erreur de syntaxe.
  Avant, il était ignoré.
- **`trier`** sur des éléments incomparables (tous) : erreur. Avant, une
  liste mal triée, sans message.
- **Modules** (tous) : cherchés à côté du fichier qui les importe, et non
  plus dans le dossier courant ; exécutés une seule fois ; leur niveau
  principal ne voit plus les variables du fichier qui les importe.
- **`liste[nombre]`** et les autres types paramétrés non pris en charge :
  refusés dès la lecture du programme, même si la fonction n'est jamais
  appelée. Écrire `liste`.
- **Hasard** (tous) : `aleatoire_graine(n)` donne enfin toujours la même
  suite ; avant, la graine était ignorée.
- **Réels** (tous) : le dernier chiffre d'un sinus, d'une exponentielle,
  d'un logarithme ou d'une puissance peut changer ; `log10(1000.0) = 3` est
  maintenant vrai.

### Limites actuelles

- `fari compiler` accepte un **sous-ensemble** du langage et refuse le
  reste, avec la construction en cause. L'interpréteur reste le mode normal.
  Des 63 programmes de `exemples/`, 3 se compilent (`bonjour`,
  `premiers_pas`, `tris`) : les classes (`archet`), `global`, les fractions
  exactes, et les modules jeux, fenêtres, musique et science ne sont pas
  encore pris en charge.
- **macOS : un programme compilé, reçu par téléchargement, est bloqué par
  Gatekeeper**, car il n'est pas notarié par Apple (constaté sur les 4
  programmes ARM64 essayés sur un Mac hors de la CI). Les programmes ont
  tourné sur le Mac à puce Apple de la CI, pas sur un vrai Mac Intel.
- **Windows** : x86-64 seulement ; l'exécutable n'est pas signé. Essayé sur
  le Windows de la CI, pas avec Defender ou SmartScreen sur la machine d'un
  utilisateur.
- **Sans runtime** (niveau 4) : programmes entièrement typés seulement, sous
  Linux et Windows x86-64 ; pas encore macOS.
- Fari lui-même (l'interpréteur et le compilateur) n'est publié que pour
  Linux, x86-64 et ARM64.

Le détail : « Limites actuelles » de [`COMPILATION.md`](COMPILATION.md).

### `fari compiler` : un exécutable sans interpréteur

- **`fari compiler programme.fari -o programme`** compile un programme en
  exécutable natif **autonome et statique** : ni interpréteur, ni Fari, ni
  bibliothèque du système. Il marche même dans un conteneur vide.
  Le sous-ensemble compilé comprend l'arithmétique (entiers sans limite,
  réels), les textes, les booléens, les variables, les conditions, les
  boucles `in quant` et `de … jusques a`, les fonctions, récursives
  comprises, `dist` et `lever`. Les messages d'erreur, les lignes et les
  codes de sortie sont ceux de l'interpréteur. Les constructions pas encore
  prises en charge sont refusées avec la ligne et la raison. Voir
  [`COMPILATION.md`](COMPILATION.md).
- Chaîne de compilation en crates séparés :
  - `fari-ir`, une représentation intermédiaire indépendante du générateur
    de code ;
  - `fari-gen-cranelift`, le code machine, généré par Cranelift ;
  - `fari-runtime`, une petite runtime séparée de l'interpréteur ;
  - `fari-abi`, le contrat binaire entre le code et la runtime.

  Un éditeur de liens écrit pour Fari insère le code dans le « socle »
  (la runtime en exécutable statique) : pas besoin de `ld` ni de
  compilateur C.
- Le socle est cherché à côté de `fari`, puis dans l'arbre de compilation.
  Sinon, il est **téléchargé une fois** depuis la release de la même
  version (empreinte SHA-256 vérifiée) et gardé dans le cache
  (`~/.cache/fari/socles/<version>/`). Les releases le joignent
  (`fari-socle-linux-x86_64`).
- Deux processeurs : x86-64 et **ARM64** (`--cible linux-aarch64`, par
  défaut celui de la machine). L'éditeur de liens applique les relocations
  ARM64. Les releases joignent les deux socles.
- **Windows x86-64** (`--cible windows-x86_64`, depuis Linux) : un `.exe`
  qui n'importe que des DLL de Windows lui-même. Éditeur de liens PE/COFF
  écrit pour Fari (`lieur_pe.rs`) ; socle construit avec MinGW et joint
  aux releases. Le corpus différentiel tourne sous Wine (en local) et sur
  un vrai Windows (CI). Le contrat runtime passe en version 2 : une valeur rendue
  par un service est écrite à une adresse reçue en premier paramètre.
- **macOS** ARM64 et x86-64 (`--cible macos-aarch64`, `--cible
  macos-x86_64`, depuis n'importe quel système) : un exécutable qui ne
  dépend que de la bibliothèque du système, **signé ad hoc** (sans quoi un
  Mac à puce Apple refuse de le lancer). Éditeur de liens Mach-O écrit pour
  Fari (`lieur_macho.rs`) : nouveaux segments avant `__LINKEDIT`, commandes
  de chargement et « chained fixups » mis à jour, signature recalculée.
  Socles construits sur un Mac et joints aux releases.
  **Essayé sur un vrai Mac** à puce Apple (CI, macOS 15.8.3) : les 148
  programmes du corpus (74 ARM64, 74 x86-64 par Rosetta 2) y tournent,
  signature acceptée par `codesign --verify --strict`, sortie, erreurs et
  code de retour identiques à ceux de l'interpréteur, pile épuisée et
  sortie fermée comprises. Pas encore essayé sur un vrai Mac Intel.
- Tests différentiels (`tests/compilation.rs`) : chaque programme du corpus
  tourne interprété **et** compilé, et la sortie, les erreurs et le code de
  retour doivent être identiques.

### Sans runtime (niveau 4, jalon 1)

- Sous Linux (x86-64 et ARM64), un programme **entièrement typé** se
  compile sans runtime ni socle : `fari compiler fib.fari -o fib` donne un
  PIE statique de 4 496 octets (4 144 pour ARM64), sans interpréteur ni
  table dynamique, même quand aucun socle n'est disponible. Le code vient
  de Cranelift, plus quelques instructions écrites à la main (point
  d'entrée, appel système, changement de pile, retour de signal),
  documentées avec leur source en assembleur et vérifiées au désassemblage.
  Sont acceptés : fonctions et variables `entier`/`bool` (réels et booléens
  déduits), arithmétique vérifiée, comparaisons, `et`/`ou`/`non`, `si`,
  boucles, `cessar`, `avant`, récursion, `dist`, `lever`, modules. Mêmes
  sorties, messages et codes que l'interpréteur, pile épuisée (message de
  Rust, SIGABRT) et sortie fermée (141) comprises.
- Réels sans runtime : affichage (l'algorithme de l'interpréteur,
  transcrit en code Cranelift, comparé à lui sur des réels au hasard),
  `%` entre réels (`fmod` de musl transcrit), calculs mêlés d'entiers,
  infinis, NaN, division et modulo par zéro. `//` et `**` avec un réel
  restent refusés.
- Fonctions prédéfinies sans runtime : `abs`, `min`, `max`, `racine`,
  `signe`, `entier`, `reel`, `plancher`, `plafond`, `arrondir`,
  `troncature` et leurs autres noms, comparées à l'interpréteur (cas
  limites, erreurs, valeurs au hasard). Un résultat entier sans limite
  (`plancher(x)`, `abs(n)`…) va dans un `entier` typé, avec l'erreur de
  l'interpréteur s'il n'y tient pas. La racine d'un négatif arrête le
  programme avec le même message et le même code qu'avec le socle
  (différence voulue : l'interpréteur écrit un nombre complexe).
- Les fonctions lisent les variables `entier`, `reel`, `bool` et `texte`
  du niveau principal comme l'interpréteur : une copie prise à leur
  définition, que chaque appel retrouve intacte.
- **Textes sans runtime** : variables, paramètres et résultats `texte`,
  `+` entre deux textes, `*` (répétition par un entier), comparaisons de
  deux textes, `longueur`, `dist`. Le comptage des références est celui
  de la runtime ; l'allocateur est généré par Cranelift (petits blocs
  gardés par classe, grands blocs rendus au système aussitôt). Mémoire
  épuisée et taille impossible : les messages de Rust, puis l'arrêt du
  socle ; `"ab" * n` avec n = 10¹⁵ donne exactement la sortie de
  l'interpréteur. Comparés à l'interpréteur et au socle (cas limites,
  erreurs, programmes au hasard, charge dans 64 Mo d'espace d'adresses) ;
  un mode instrumenté réservé aux tests (`FARI_INSTRUMENTE`) vérifie
  qu'aucun texte n'est perdu ni libéré deux fois. L'index et les
  méthodes des textes restent refusés. Vérifiés aussi sur le vrai Windows
  par la CI : mêmes sorties, même arrêt que le socle (`0xC0000409`),
  charge sous un plafond de 64 Mo (pic 3,4 Mo).
- **Nombres et booléens mis en texte sans runtime** : `+` entre un texte
  et un entier, un réel ou un booléen (dans les deux ordres), donc les
  textes interpolés (`"n = {n}"`, sans mise en forme), et `texte(x)`
  (`str`, `chaine`, `en_chaine`). La valeur s'écrit comme `dist` l'écrit,
  par les mêmes fonctions ; un booléen devient une constante, sans
  allocation. Comparés à l'interpréteur et au socle (entiers extrêmes,
  réels particuliers, plus de 64 morceaux interpolés, erreurs, programmes
  au hasard, charge dans 64 Mo d'espace d'adresses, mode instrumenté),
  sous Linux x86-64, ARM64 (qemu), Wine et le vrai Windows de la CI
  (charge sous un plafond de 64 Mo : pic 1,5 Mo, socle 4,7 Mo).
- **Caractères des textes sans runtime** : `t[i]` (index entier, à partir
  de 1, négatif depuis la fin), tranches avec pas (`t[a..b pas p]`), `in`
  et `non in` (la valeur de gauche mise en texte), `por cadhuna c in t`
  et `t[i] <- x`, avec les positions et les messages de l'interpréteur.
  `t[i] <- x` fait toujours un texte neuf : les copies (variable, argument,
  copie du niveau principal dans une fonction) ne changent pas. Parcours
  en un seul passage (2 000 001 caractères en 61 ms) ; `in` par
  l'algorithme « Two-Way » de la bibliothèque de Rust, linéaire quel que
  soit le motif, mais plus lent que dans le socle. Une boucle sur `t[i]`
  reste quadratique, comme avec le socle et l'interpréteur : `por cadhuna`
  est conseillé. Comparés à l'interpréteur et au socle (cas limites,
  textes partagés, erreurs, programmes au hasard, motifs défavorables, charge
  dans 64 Mo d'espace d'adresses, mode instrumenté), sous Linux x86-64,
  ARM64 (qemu), Wine et le vrai Windows de la CI (charge sous un plafond
  de 64 Mo : 143 ms, pic 2,1 Mo ; socle 382 ms, 11,6 Mo).
- **Listes typées sans runtime** : `liste[entier]`, `liste[reel]`,
  `liste[bool]` et `liste[texte]` en variables, paramètres, résultats et
  valeurs par défaut ; `l[i]`, `l[i] <- x`, `longueur`, tranches avec
  pas, `+`, `l * n`, `=`, `in`, mise en texte, `por cadhuna`, `ajouter`,
  `inserer`, `pop`, `vider`, `copier`. Mêmes règles de typage et de
  partage, mêmes messages que l'interpréteur ; un élément d'un autre type
  est refusé à la compilation, une liste sans type rangée dans une
  variable aussi (le socle la prend). Comparées à l'interpréteur et au
  socle (chaque opération, cas limites, règles de partage, liste changée
  pendant son parcours, erreurs, refus, mémoire épuisée, charge d'un
  million d'`ajouter` et de 200 000 petites listes dans 64 Mo d'espace
  d'adresses, mode instrumenté qui compte désormais les blocs des textes
  et des listes), sous Linux x86-64, ARM64 (qemu) et Wine. Sous Linux
  x86-64, la charge prend 0,035 s avec un pic de 8,1 Mo (le socle :
  0,148 s, 15,9 Mo), et les opérations mesurées une à une sont de 1,4 à
  7 fois plus rapides qu'avec le socle. Le programme de chaque opération fait 35 408 octets
  (le socle : 919 408).
- **Listes de listes sans runtime** : `liste[liste[entier]]`,
  `liste[liste[liste[texte]]]`… (63 niveaux au plus), avec les opérations
  des listes à chaque niveau et `copie_profonde`, selon les règles de
  l'interpréteur : naissance typée à chaque niveau neuf, lignes partagées
  (`[[0] * 2] * 2`, `m[i]`, `+`, tranches, `copier()`), copiées par
  `copie_profonde` ; mêmes messages. Une liste de listes dont les lignes ne sont pas neuves, à une
  place typée (tranche ou `copier()` d'une liste sans type, ligne prise
  dans une liste sans type), est refusée à la compilation, comme
  l'interpréteur la refuse au lancement (le socle la prend). Comparées à
  l'interpréteur et au socle (chaque opération sur deux et trois niveaux,
  cas limites jusqu'à cinq niveaux, module, 15 erreurs pendant que des
  matrices de textes sont vivantes, 9 refus, charge d'une matrice de
  300 × 300 et de 50 000 petites matrices dans 64 Mo d'espace d'adresses,
  mode instrumenté : aucune fuite, même après une erreur), sous Linux
  x86-64, ARM64 (qemu) et Wine. Sous Linux x86-64, de 3 à 6,5 fois plus
  rapides qu'avec le socle (produit de deux matrices de 200 × 200 :
  0,130 s contre 0,719 s ; charge : 0,098 s et 2,0 Mo contre 0,518 s et
  3,5 Mo) ; le programme des matrices fait 55 328 octets (le socle :
  971 440).
- **Tri sans runtime** : `trier(l)` (une liste neuve) et `l.trier()` (sur
  place), et leur nom anglais `sort`, pour toutes les listes typées, listes
  de listes comprises. Même tri par fusion que l'interpréteur, stable, avec
  les mêmes comparaisons dans le même ordre (`NaN` compris) ; mêmes règles
  de naissance et de partage des lignes. `trier(l, f)`, une liste mêlée ou
  une valeur qui n'est pas une liste sont refusées à la compilation (le
  socle les prend, avec les messages de l'interpréteur). Comparé à
  l'interpréteur et au socle (chaque type d'éléments, deux et trois
  niveaux, programmes au hasard, erreurs, 17 refus, charge dans 64 Mo
  d'espace d'adresses, mode instrumenté), sous Linux x86-64, ARM64 (qemu)
  et Wine. Sous Linux x86-64, de 3 à 20 fois plus rapide qu'avec le socle
  (un million d'entiers triés trois fois : 0,329 s contre 3,763 s).
- **Dictionnaires typés sans runtime** : `dict[texte, V]`, V étant
  `entier`, `reel`, `bool`, `texte` ou une liste typée, en variables,
  paramètres, résultats et valeurs par défaut ; `d[k]`, `d[k] <- v`, `in`,
  `=`, `por cadhuna k, v in d`, `obtenir` avec un défaut, `definir`,
  `retirer`, `mettre_a_jour`, `cles`, `valeurs`, `copier`, `vider`,
  `copie_profonde`. Même ordre des clés que l'interpréteur, y compris
  après un retrait et quand le dictionnaire change pendant son parcours ;
  mêmes messages. Les formes non prises en charge (dictionnaire sans type,
  `obtenir` sans défaut, calcul direct sur `d[k]`…) sont refusées avec ce
  qu'il faut écrire, et le socle les prend. Pour un calcul direct sur `d[k]`
  ou `l[i]`, le message donne la variable typée à écrire, avec le code du
  programme (`quet n: entier <- scores["ana"]`, puis
  `scores["ana"] <- n + 1`). `exemples/tris.fari`, une fois annoté, se
  compile sans runtime (environ 24 Ko) avec la même sortie.
  Comparé à l'interpréteur et au socle (chaque type de valeurs, clés de
  même empreinte, milliers de clés, programmes au hasard, 13 erreurs,
  52 refus, charge dans 64 Mo d'espace d'adresses, mode instrumenté), sous
  Linux x86-64, ARM64 (qemu) et Wine. Sous Linux x86-64, de 3 à 50 fois
  plus rapide qu'avec le socle (un million de comptages : 0,094 s contre
  0,698 s).
- Mode choisi tout seul (niveau 4 si possible, socle sinon), affiché en
  une ligne avec la raison ; `--autonome` l'exige et refuse en nommant la
  première construction fautive (pour un entier non annoté : ce qu'il faut
  écrire ; pour un type manquant ou refusé : les types permis, listes
  et dictionnaires typés compris) ; `--socle` exige la runtime.
- **Windows x86-64** : `fari compiler --cible windows-x86_64` choisit le
  niveau 4 comme sous Linux, avec le même repli sur le socle. Un `.exe`
  sans runtime ni socle (fib(27) : 5 632 octets), tout entier généré par
  Cranelift, qui n'importe que dix fonctions de `KERNEL32.dll` (liste dans
  COMPILATION.md). Adresse de chargement au hasard comme le socle, aucune
  adresse absolue dans le code. Comme le socle : pile épuisée (la ligne de
  Rust, puis `0xC00000FD`), erreurs (code 1), sortie fermée (code 141), et
  vers une console de l'UTF-16 par `WriteConsoleW`, sans toucher à la page
  de code. Vérifié par la CI sur un vrai Windows : les 52 programmes des
  tests du niveau 4, fib dans une image que Windows doit déplacer, et un
  texte accentué dans une vraie console (écran lu identique, page de code
  inchangée). Non testés : un vrai Windows en local, les caractères hors
  du plan de base dans une console, Defender et SmartScreen chez un
  utilisateur.
- **Arrondis identiques partout** : `arrondir`, `plancher`, `plafond` et
  `troncature` passent par ceux de musl (crate libm, dans `fari-commun`),
  pour l'interpréteur et le socle. Sous Windows, le `round` de mingw-w64
  donnait 1 pour 0.49999999999999994 : le socle Windows arrondissait
  autrement que l'interpréteur.
- Un seul algorithme d'affichage des réels, sans `fmt`
  (`fari-commun/src/reel.rs`), pour l'interpréteur et la runtime : vérifié
  au bit près contre l'ancien, gardé comme oracle dans les tests (cas
  limites, 400 000 valeurs au hasard à chaque lancement ; un milliard une
  fois, par le test ignoré `grand_balayage`).

### Programmes autonomes pour un autre système

- **`fari --empaqueter jeu.fari --cible linux-aarch64`** produit le
  programme pour un autre système. Le `fari` de ce système est pris dans
  la release de la même version de Fari : téléchargé une fois, avec son
  empreinte SHA-256 vérifiée, puis gardé dans le cache
  (`~/.cache/fari/bases/<version>/<système>/`). **`--base chemin/fari`**
  prend à la place un `fari` déjà là. Son système est lu dans son en-tête
  (ELF, PE ou Mach-O) et vérifié. Tout est contrôlé avant le moindre
  téléchargement : syntaxe, modules, fichiers, système connu.
- Les releases joignent aujourd'hui Fari pour `linux-x86_64` et
  `linux-aarch64`. Les noms `windows-x86_64`, `macos-aarch64` et
  `macos-x86_64` sont déjà reconnus ; leurs programmes arriveront avec
  les releases pour ces systèmes. `fari --mettre-a-jour` sait déjà lire
  leurs archives (`.zip` pour Windows).

### Sous-ensemble typé (interpréteur et compilation)

- **`quet x: entier <- 5`** : variable typée, vérifiée à la déclaration
  et à chaque affectation (`entier`, `reel`, `bool`, `texte`).
- **`savir f(n: entier) rend entier:`** : type du résultat, vérifié à
  chaque `rendre` (et à la fin d'une fonction sans `rendre`). Il vaut
  aussi pour les fonctions anonymes et les méthodes.
- Un **`entier` typé tient sur 64 bits** : un calcul entre entiers typés
  qui en sort est une erreur claire (« Dépassement : … ne tient pas dans
  un entier de 64 bits (entier typé). »), dans les deux modes. Sans
  annotation, rien ne change.
- Dans le REPL et le shell interactif (`fari --shell`), une variable typée
  le reste d'une entrée à l'autre. Une entrée qui échoue en route ne
  laisse pas de type à ses variables.

### Listes et dicts (interpréteur)

- Une **liste qui se contient elle-même** (`l.ajouter(l)`) ne fige plus le
  programme. Elle s'affiche `[1, [...]]` ; de même un dict (`{...}`) et
  une instance (`<Nom ...>`). Le même objet comparé à lui-même est égal.
  Deux structures circulaires distinctes dont la comparaison ne finirait
  pas (`==`, `<`, `in`, `.index()`…) donnent une erreur claire :
  « Comparaison impossible : structure circulaire ». `copie_profonde`
  d'une structure circulaire rend une copie circulaire de la même façon.
- **`trier`** (et `.trier()`, `trier_par`) sur des éléments incomparables
  lève l'erreur de « < » (« Comparaison '<' invalide entre entier et
  texte ») et laisse la liste telle quelle. Avant, le résultat dépendait
  de l'algorithme de tri de Rust. Le tri est un tri par fusion stable,
  dont l'ordre des comparaisons est fixé (`crates/fari-commun`, partagé
  avec les programmes compilés).
- **Listes typées** : `liste[entier]`, `liste[reel]`, `liste[bool]`,
  `liste[texte]`, dans l'interpréteur et les programmes compilés (avec
  ou sans runtime). Une nouvelle liste naît typée à un
  endroit annoté (littéral, `[]`, compréhension, `+`, `*`, tranche,
  `copier()`, `sous_liste()`, prédéfinies qui créent une liste neuve) ;
  une liste qui existe déjà ne change jamais de type (une liste sans type
  est refusée : `a.copier()` la convertit). Le type vit sur la liste :
  chaque ajout est vérifié, par n'importe quel nom, et un ajout refusé
  laisse la liste intacte. Liste typée + liste sans type : une liste
  typée, dans les deux ordres. Voir [`Fari.md`](Fari.md).
- **Listes typées imbriquées** : `liste[liste[entier]]`,
  `liste[liste[liste[texte]]]`… (63 niveaux au plus), dans l'interpréteur
  et les programmes compilés, avec ou sans runtime (voir « Listes de
  listes sans runtime » plus haut). Chaque liste vérifie son niveau : les
  lignes d'une `liste[liste[entier]]` sont des `liste[entier]`. Les listes
  qu'une expression crée, à chaque niveau, naissent du type de leur place :
  aux endroits annotés, et quand elles entrent dans une liste typée
  (`m.ajouter([1, 2])`, `inserer`, `etendre`, `m[i] <- [1, 2]`,
  affectation de tranche, `m + [[3]]`). Une liste sans type qui existe déjà
  est refusée, même dans un littéral neuf (`[u, [1]]`), et n'est jamais
  modifiée. Les messages donnent le chemin de l'élément : « Variable 'm' :
  élément 2, élément 1 — type 'entier' attendu, reçu 'reel' (valeur :
  2.5). ». Le littéral répété partage ses lignes (`[[0] * 2] * 2`) ;
  `copie_profonde` les sépare, et c'est la façon de convertir une liste
  sans type : à une place typée, `copie_profonde(u)` crée des listes
  typées à tous les niveaux sans toucher à `u` (à une place `liste[T]`
  aussi, où elle était refusée). `trier` et `inverser` gardent les lignes
  de leur argument : pour une matrice sans type, `copie_profonde(trier(u))`
  à la place typée. Contrat du socle : version 6. Voir [`Fari.md`](Fari.md).
- **Dictionnaires typés** : `dict[texte, entier]`, `dict[texte, reel]`,
  `dict[texte, bool]`, `dict[texte, texte]` et
  `dict[texte, liste[entier]]`… (listes de toute profondeur), dans
  l'interpréteur et les programmes compilés, avec ou sans runtime (voir
  « Dictionnaires typés sans runtime » plus haut).
  Mêmes règles que les listes typées : un dictionnaire neuf naît typé à un
  endroit annoté, un dictionnaire qui existe déjà ne change jamais de type,
  chaque ajout est vérifié (`d[k] <- v`, `d[k] +<- v`, `definir`,
  `mettre_a_jour`, et les prédéfinies qui écrivent dans un dictionnaire),
  et un ajout refusé ne change rien. Les messages citent la clé :
  « Variable 'algos' : clé 'tri rapide', élément 2 — type 'entier' attendu,
  reçu 'texte' (valeur : a). ». Les dictionnaires sans type ne changent
  pas. Contrat du socle : version 7. Voir [`Fari.md`](Fari.md).
- **`de i: entier <- a jusques a b`** : la variable de boucle est un entier
  typé, dans l'interpréteur et les programmes compilés. Sans runtime, elle
  se calcule donc directement (plus besoin de `quet k: entier <- i`). Les
  bornes d'une boucle annotée doivent être des entiers.
- La valeur par défaut d'un paramètre de **méthode** annoté `liste[T]` naît
  typée et elle est vérifiée, comme pour une fonction (avant, elle restait
  sans type).
- `graphe_ajouter_arete` et `graphe_ajouter_noeud` vérifient tout avant le
  premier ajout : un refus (graphe dont le programme a remplacé une liste
  par une liste typée) laisse le graphe intact.
- Trois messages des listes typées changent (l'erreur reste une erreur).
  L'erreur vient maintenant après le calcul de toute l'expression : dans
  `quet l: liste[entier] <- [1, "a"] + f()`, `f` est appelée avant
  l'erreur. Les éléments sont numérotés dans la liste finale
  (`quet l: liste[entier] <- [1] + [2.5]` : « élément 2 », avant
  « élément 1 »). `l +<- [8, "z"]` donne « Opération '+' : élément de
  liste[entier] — … » au lieu de « Variable 'l' : élément 2 — … ». Un
  programme qui attrape l'erreur avec `assaier` peut voir la différence :
  les effets de bord (ici l'appel de `f`) ont lieu avant l'erreur.
- Les autres **types paramétrés** (`liste[nombre]`, `liste[liste[nombre]]`,
  `dict[texte, nombre]`) sont refusés dès la lecture du programme : « Le
  type « liste[nombre] » n'est pas encore pris en charge : annotez
  « liste », sans le type des éléments. » Avant, l'annotation était
  acceptée mais aucune valeur ne pouvait la satisfaire. `liste[liste]` :
  « Le type « liste[liste] » n'est pas pris en charge : écrivez le type
  des éléments (liste[liste[entier]]…), ou « liste ». »
  `dict[entier, texte]` : « […] les clés sont des textes, écrivez
  « dict[texte, texte] ». »
- Une **compréhension** sur une valeur qui ne se parcourt pas
  (`[x por cadhuna x in 5]`) donne son erreur avec la ligne (« Ligne 2 —
  'entier' n'est pas itérable. ») ; avant, l'erreur n'avait pas de ligne.

### Modules (`querre`) : règles communes, et compilés

- **Chemin** : un module est cherché à côté du fichier qui l'importe (en
  mode interactif : dans le dossier courant). Avant, toujours dans le
  dossier courant : `fari sous/prog.fari` ne trouvait pas `sous/m.fari`.
- **Exécuté une seule fois** : les imports suivants (même par un autre
  module) rendent le même module ; `querre "m" comme M` puis `comme N`
  partagent ses variables. Avant, il s'exécutait à chaque `querre`.
- **Import circulaire** refusé : « 'querre': import circulaire (a.fari →
  b.fari → a.fari). » au lieu d'un débordement de pile.
- **Isolé** : un module ne voit pas les variables du fichier qui
  l'importe. `querre "m"` copie tous ses noms, `querre a, b de "m"` ceux
  qu'il cite.
- **Ses fonctions voient son module**, quel que soit le fichier qui les
  appelle (avant : seulement par `M.f()`, et une fonction importée par
  `de` ne trouvait pas les autres fonctions de son module), et y modifient
  les variables définies après elles. Une fonction de module à qui il
  manque un argument dit « (attendu 1, reçu 0) » comme les autres (elle
  passe désormais par le même appel).
- **Erreurs** : une erreur dans le code d'un module cite son fichier
  (`[m.fari] Ligne 3`), une erreur de syntaxe aussi, à sa ligne. Avant,
  le fichier du programme, avec la ligne du module.
- **Programmes autonomes** (`fari --empaqueter`) : modules rangés sous ce
  même chemin relatif.
- **Compilés** : `fari compiler` intègre les modules au programme (voir
  `COMPILATION.md`). Module absent, erreur de syntaxe dans un module ou
  import circulaire : erreurs de compilation. Les erreurs du programme
  compilé citent aussi le fichier du module.

### Corrections de l'interpréteur (trouvées en préparant la suite de la compilation)

- **Déballage strict** : `quet a, b <- v` demande autant de valeurs que de
  noms. « Déballage : 2 noms pour 3 valeurs. », « Déballage : 'entier'
  n'est pas itérable. » Avant, une valeur manquante devenait `nul` et une
  valeur en trop était ignorée, sans message.
- **Un seul `si damno` par `assaier`** : le premier attrape toutes les
  erreurs, un second ne serait jamais exécuté. C'est désormais une erreur
  de syntaxe ; avant, il était ignoré en silence.
- **`f(1)` quand `f` est une variable** qui n'est pas une fonction :
  « 'entier' n'est pas appelable. » au lieu de « Fonction 'f' inconnue. ».
  Une fonction prédéfinie de même nom l'emporte toujours. Même message
  dans un programme compilé.
- Plus de suggestion « Vouliez-vous dire… ? » pour un nom d'**une seule
  lettre** (« f » suggérait « e »).
- **`aleatoire_graine(n)`** sème vraiment le hasard : même graine, même
  suite. Avant, la graine était ignorée. Le générateur (xoshiro256++) est
  dans `fari-commun`, pour donner la même suite dans les programmes
  compilés. Il sert à `aleatoire`, `aleatoire_entier`, `melanger`,
  `choisir`, `aleatoire_echantillon`, aux lois `alea_…` et
  `aleatoire_…`, et à `matrice_aleatoire`. Un `fil(…)` reçoit une graine
  tirée du générateur de son parent. Mots de passe, clés et UUID gardent
  le hasard du système.
- **`alea_decimal()`** rend un réel ; il partait dans `aleatoire_entier`
  (« aleatoire_entier(): entiers requis. »).
- **`aleatoire_uniforme(a, a)`** rend `a` ; la bibliothèque de Rust
  paniquait (« cannot sample empty range »).
- **`[1, 0, 0] × [0, 1, 0]`** : l'erreur cite « × », plus « * ».
- **Bloc sans `ci fine`** : un bloc que la fin du fichier atteint avant son
  `ci fine` est une erreur de syntaxe, à la ligne de son en-tête (« bloc
  sans « ci fine » : il irait jusqu'à la fin du fichier »). Avant, il
  avalait en silence toute la suite du fichier : un `dist` placé après un
  `si` non fermé ne s'exécutait que si la condition était vraie. Le mode
  interactif attend toujours la suite d'un bloc ouvert.
- **Valeur par défaut d'un paramètre annoté** vérifiée comme un argument :
  « 'f' : valeur par défaut de 'n' — type 'entier' attendu, reçu 'texte'
  (valeur : x). », à la ligne de l'appel. Avant, `savir f(n: entier <-
  "x")` donnait un texte dans une variable `entier`. Dans les programmes
  compilés, la même vérification remplace le refus de compiler une valeur
  par défaut qui n'était pas un littéral du type.
- **`generer_mot_de_passe(n, "")`** : « jeu de caractères vide » au lieu
  d'un plantage ; une longueur négative est une erreur (elle devenait un
  nombre immense).
- **`env_obtenir_tout()`** ne plante plus sur une variable
  d'environnement qui n'est pas en UTF-8 : elle est laissée de côté
  (`variable_systeme` la rend `nul`), comme dans les programmes compilés.
  Même correction pour `export` et la complétion des `$VAR` du shell.
- **`env_definir("", …)`**, un nom avec « = » ou un caractère nul (et
  `env_supprimer` sur ces noms) : message « nom de variable invalide » au
  lieu d'un plantage ; de même pour une valeur avec un caractère nul.
- **`sinus`, `cosinus`, `tangente`** (et `sin`, `cos`, `tan` du calcul
  symbolique) : un même code pur Rust (crate `libm`, dans `fari-commun`)
  dans l'interpréteur et les programmes compilés, sur tous les systèmes.
  Avant, l'interpréteur prenait la bibliothèque mathématique du système
  (glibc, MinGW, Apple), dont le dernier chiffre peut différer de celle des
  programmes compilés.
- **Toutes les fonctions réelles non exactes** suivent : `asin`, `acos`,
  `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`,
  `exp`, `ln`, `log`, `log10`, `log2`, `puissance` et `**` entre réels
  (aussi `2 ** -3`), la racine cubique, la fonction Γ des coefficients
  binomiaux réels et les lois `alea_normale`, `aleatoire_gaussien`,
  `alea_exponentielle`. Sur un balayage de 486 valeurs, 33 différaient
  (souvent d'un bit) entre glibc, que prenait l'interpréteur sous Linux,
  et `libm` ; elles sont maintenant identiques dans les deux modes, ce que
  vérifie un test au bit près, aussi sur ARM64, Windows et macOS.
- **`log(x)`, `log10(x)`, `log2(x)` entre réels** : `log10` et `log2` de
  `libm`, exacts sur leurs puissances, au lieu de `ln(x) / ln(b)` :
  `log(1000.0)` vaut exactement 3 (avant 2.9999999999999996, affiché 3.0
  mais `log(1000.0) = 3` était faux). Entre entiers, `log(1000)` reste
  exact comme avant.

### Listes, dictionnaires, fonctions prédéfinies et méthodes de texte compilés

- **`fari compiler` accepte les listes** : littéraux, lecture `l[i]`,
  tranches `l[a..b pas p]`, affectations `l[i] <- v`, `l[i] +<- v`,
  `l[a..b] <- [...]`, toutes les méthodes de liste, `+`, `*`, égalité,
  ordre, vérité, annotation `liste`. Une liste est partagée comme dans
  l'interpréteur. Les erreurs (index hors bornes, pas nul, méthode
  inconnue, tri d'éléments incomparables…) sont les mêmes, avec la même
  ligne. Également l'**indexation des textes** : `t[i]`, `t[a..b]`, et
  `t[i] <- "x"`, `t[a..b] <- "xy"`, qui réaffectent le texte refait.
- **`x in l`**, `x non in l`, `∈`, `∉` (listes et textes) sont compilés.
- **`por cadhuna`** (une ou plusieurs variables) et les **compréhensions
  de liste** (`[x * 2 por cadhuna x in l si x > 0]`) sont compilés : sur
  les éléments pris au départ, comme l'interpréteur, avec les mêmes
  erreurs.
- **Dictionnaires** compilés : littéraux (la clé est le texte affiché,
  comme dans l'interpréteur), `d[cle]`, `d[cle] <- v`, toutes les
  méthodes, égalité, `in`, parcours des clés ou des paires
  (`por cadhuna k, v in d`), compréhensions `{k: v por cadhuna …}`,
  annotation `dict`, mêmes erreurs (« Clé 'b' introuvable. »). L'ordre
  des clés est celui de l'interpréteur (même table ordonnée, `indexmap`).
- **Fonctions prédéfinies** compilées (avec leurs autres noms) :
  `longueur`, `type`, `texte`, `entier`, `reel`, `abs` (et `|x|`), `min`,
  `max`, `somme`, `trier`, `inverser`, `joindre`, `diviser`,
  `majuscules`, `minuscules`, `remplacer`, `intervalle`, `copie_profonde`,
  les tests `est_…` (types, nombres, textes), `entree`, `lire` et
  `ecrire` avec leurs encodages. Mêmes résultats et mêmes erreurs que
  l'interpréteur, y compris les règles de ses fonctions mathématiques
  (`entier("1_000")`, `reel` avec un entier sans limite, `abs` terme à
  terme). Les calculs sur les textes et les encodages sont désormais dans
  `fari-commun`, partagés par les deux modes. Une autre fonction
  prédéfinie est refusée par le compilateur, qui la nomme avec la ligne ;
  un nom inconnu donne, comme dans l'interpréteur, « Fonction 'x'
  inconnue. » (avec sa suggestion) quand l'appel s'exécute.
- **Méthodes des textes** compilées : `.majuscule()`, `.sous_chaine()`,
  `.trouver()`, `.rembourrer()`… et celles qui sont des fonctions
  prédéfinies déjà compilées (`.diviser()`, `.remplacer()`…). Une méthode
  inconnue donne l'erreur de l'interpréteur avec sa suggestion. Les
  méthodes des textes et le calcul des suggestions sont désormais dans
  `fari-commun`.
- Les autres méthodes de texte (`.titre()`, `.regex_teste()`…), les
  méthodes des entiers sans limite, et `intervalle` avec des textes, `∞`
  ou des entiers sans limite, ne sont pas encore compilés : le programme
  s'arrête à cet appel avec un message clair et la ligne.
- Le contrat runtime passe en version 3 (étiquette des listes, services
  des listes et des dictionnaires, appartenance, parcours). La runtime
  libère une liste ou un dictionnaire sans récursion, même imbriqué un
  million de fois. Une structure circulaire reste en mémoire jusqu'à la
  fin du programme (comptage de références seul) ; l'imbrication très
  profonde est la deuxième différence voulue avec l'interpréteur, après la
  profondeur de récursion.
- Corpus différentiel : 253 nouveaux programmes (79 pour les listes, 26
  pour l'indexation des textes, 13 pour `in`, 22 pour `por cadhuna` et les
  compréhensions, 23 pour les dictionnaires, 79 pour les fonctions
  prédéfinies, 11 pour les méthodes des textes), identiques interprétés
  et compilés sous Linux x86-64, ARM64 (qemu) et Windows (Wine).
  **Essayés sur un vrai Mac** à puce Apple (CI, run 51622800575,
  macOS 15.8.3) : tous sauf celui qui lit l'entrée standard, soit 252
  programmes de plus pour ARM64 et autant pour x86-64 par Rosetta 2
  (652 en tout), signature acceptée par `codesign --verify --strict`,
  sortie, erreurs et code de retour identiques à ceux de l'interpréteur.

### `assaier` et valeurs par défaut compilés

- **`assaier` / `si damno e` / `finalement`** sont compilés, avec la
  sémantique de l'interpréteur : portée du corps, `e` reçoit le message
  sans ligne ni suggestion, `finalement` à toute sortie (fin, erreur,
  `rendre`, `cessar`, `avant`), son erreur ou sa sortie l'emporte, un
  `cessar` hors boucle n'est pas attrapé. Dans l'IR, une erreur va au bloc
  du `si damno` (`SiEchec.vers`) ; un `finalement` est recopié sur chaque
  sortie.
- **Valeurs par défaut des paramètres** compilées : calculées à chaque
  appel, dans l'ordre, par la fonction appelée, comme dans l'interpréteur
  (paramètre caché : le nombre d'arguments reçus). Celle d'un
  paramètre annoté est vérifiée comme un argument, à la ligne de l'appel.
  Refusé : un paramètre obligatoire après un paramètre à valeur par
  défaut.
- `exemples/premiers_pas.fari` se compile.
- Le contrat runtime passe en version 4 : services `PrendreErreur` et
  `OublierErreur`, erreur à message connu à la compilation ; la runtime
  range la suggestion (« Vouliez-vous dire… ? ») à part du message.
- Corpus différentiel : 28 nouveaux programmes (16 pour `assaier`, 12 pour
  les valeurs par défaut), interprétés puis compilés pour Linux x86-64,
  ARM64 (qemu) et Windows (Wine), et les refus restants.

### Code compilé proportionnel au programme

- Le code machine d'une fonction grossissait comme le carré de sa
  longueur : chaque ligne qui peut échouer saute au bloc de sortie, qui
  libère tous les locaux `Dyn`, et Cranelift faisait passer chacun d'eux
  en argument de chaque saut. Les locaux `Dyn` sont désormais rangés sur
  la pile (deux mots chacun) au lieu d'être des variables SSA ; les locaux
  typés restent dans les registres. Pour 40 lignes au niveau principal :
  122 Ko de code au lieu de 640 Ko, compilés en 1,9 s au lieu de 11 s
  (`fari` de développement) ; vitesse d'exécution inchangée.

### Fonctions numériques, hasard et système compilés

- **Fonctions numériques** compilées, avec les règles du module de
  mathématiques de l'interpréteur pour les nombres ordinaires : `sin`,
  `cos`, `tan`, leurs réciproques et les fonctions hyperboliques (et leurs
  autres noms), `exp`, `ln`, `log` (exact entre entiers), `log10`, `log2`,
  `racine`, `signe`, `plancher`, `plafond`, `arrondir`, `troncature`,
  `partie_fractionnaire`, `atan2`, `puissance`, `pi()`, `e()`, `clamp`,
  `modulo`, `pgcd`, `ppcm`, `est_premier`, `factorielle` (et `n!`),
  `binomial`. Listes terme à terme, booléens et textes numériques comme
  des nombres, mêmes messages (préfixés du nom appelé). Un résultat
  complexe (`racine(-4)`) arrête le programme avec un message clair : pas
  encore pris en charge.
- **Calculs partagés** : primalité (Miller–Rabin), factorielle, binomial,
  fonction Γ, logarithme des entiers sans limite et arrondis passent de
  l'interpréteur à `fari-commun` (option `nombres`, qui garde le reste du
  crate sans `std`) ; l'interpréteur et la runtime appellent le même code.
- **Hasard** compilé : `aleatoire`, `aleatoire_entier`, `melanger`,
  `choisir`, `aleatoire_choix_pondere`, `aleatoire_echantillon`, les lois
  `aleatoire_uniforme`, `aleatoire_gaussien`, `aleatoire_exponentiel`,
  `alea_uniforme`, `alea_normale`, `alea_exponentielle`, et
  `aleatoire_graine`. Les tirages selon une loi sont calculés dans
  `fari-commun` : avec la même graine, le programme compilé tire la même
  suite que l'interpréteur.
- **Système** compilé : `attendre`, `arguments` (l'exécutable d'abord,
  comme un programme empaqueté), `sortir`, `erreur`, `variable_systeme`,
  `env_contient`, `env_obtenir_tout`, `env_definir`, `env_supprimer`,
  `systeme_os`, `systeme_machine`, `fari_version`, `timestamp`. Sous
  Windows, `env_contient` ignore la casse du nom, mais les clés de
  `env_obtenir_tout()` gardent la vraie casse (`Path`) : le test du corpus
  lit donc une variable qu'il définit lui-même.
- **Noms libres** : un nom défini nulle part donne, à l'exécution, l'erreur
  de l'interpréteur « Variable 'x' inconnue. » avec la même suggestion ;
  refusé seulement si la suggestion dépendrait de la fonction appelante
  (portée dynamique). `∞` et `infini` sont compilés ; `π`, `e`, `i` et les
  fonctions employées comme valeurs sont refusés avec la raison.
- Sinus, cosinus et tangente du programme compilé : ceux de musl sur
  toutes les cibles (crate `libm`) ; ceux de MinGW sous Windows donnaient
  un autre résultat pour les très grands arguments (`cos(2 ** 70)`).
- Corpus différentiel : fonctions numériques sur des entrées de tous types
  (entiers sans limite, réels, infinis, NaN, booléens, textes, listes,
  `nul`, dictionnaires), suites tirées avec graine, système, codes de
  sortie et noms libres ; interprétés puis compilés pour Linux x86-64,
  ARM64 (qemu) et Windows (Wine).

### Fonctions comme valeurs compilées

- **Fonctions comme valeurs** : une fonction du programme se range dans une
  variable, une liste ou un dictionnaire, se passe en argument et se rend ;
  les **fonctions anonymes** (`savir(x): …`, aussi à bloc) et les
  fonctions **définies dans un bloc ou une fonction** se compilent. Comme
  dans l'interpréteur, elles reçoivent à leur création une copie des
  variables visibles qu'elles emploient. Appel d'une valeur par son nom ou
  après une expression (`table["k"](1)`, `faire(3)(4)`), mêmes messages
  (« 'entier' n'est pas appelable. », trop d'arguments, paramètre manquant
  ou de mauvais type, à la ligne de l'appel), type `savir`, affichage
  `<savir>`, égalité par identité.
- **Prédéfinies qui prennent une fonction** : `filtrer`, `cartographier`
  (et ses autres noms), `reduire`, `partition`, `trier_par`,
  `trier(l, f)`, `prendre_tant_que`, `grouper_par`, `compter_si`, `tout`,
  `aucun`, `certains`, `memoiser_auto`, `si_alors`, `repeter_appliquer`,
  `est_savir`, `composer` et `currifier` (leur message). La runtime
  rappelle le code compilé par une **porte d'entrée** que le compilateur
  produit pour chaque fonction employée comme valeur ; elle vérifie les
  arguments comme `call_user_func`. Contrat runtime–code version 4.
- Refusés avec la raison (la portée dynamique de l'interpréteur pourrait
  s'y voir) : une fonction créée qui lit un nom invisible à sa création,
  ou qui s'appelle elle-même par son nom (à définir au niveau principal) ;
  dans une fonction, l'appel d'une prédéfinie dont le nom est aussi une
  variable ailleurs ; l'emploi d'une fonction comme valeur avant sa
  définition ; une affectation libre dans une fonction qui peut être
  rappelée pendant qu'elle s'exécute.
- `somme(f, a, b)` (série du module de mathématiques) et
  `partition("do ré")` (partition musicale) arrêtent le programme compilé
  avec un message clair : pas encore pris en charge.
- Corpus différentiel : fermetures (copies, boucles, compréhensions,
  imbrications), toutes les prédéfinies appelées avec une fonction,
  erreurs et leurs lignes (instructions sur plusieurs lignes comprises),
  noms de prédéfinies portés par des variables ; interprétés puis compilés
  pour Linux x86-64, ARM64 (qemu) et Windows (Wine).

## 2.31.1 (2026-12-22) — Programmes autonomes, texte complet

### Programmes autonomes

- **`fari --empaqueter script.fari [-o programme] [--avec chemin]…`**
  fait d'un script un programme qui se lance seul, sans Fari installé :
  une copie de `fari` suivie du script, des modules qu'il charge avec
  `querre` (ceux des modules compris, même dans un bloc ou une fonction)
  et des fichiers donnés avec `--avec` (images, sons, modèles 3D,
  données ; un dossier entier). Le script lit ces fichiers sous le même
  chemin qu'avant (`image_charger("images/heros.png")`) : ils sont
  extraits une fois par version du programme dans le cache de
  l'utilisateur (`~/.cache/fari/paquets/`), et toutes les lectures de
  Fari (`lire`, `lire_octets`, `lire_csv`, `lire_json`, `lister_dossier`,
  `existe`, images, polices, sons, morceaux, modèles 3D, tableaux de
  données, FASTA…) y sont renvoyées. Le programme passe tous ses
  arguments au script et rend son code de sortie. Avant d'écrire quoi que
  ce soit, l'outil vérifie la syntaxe de chaque fichier et signale un
  module introuvable avec le fichier et la ligne qui le chargent. Par
  défaut le programme porte le nom du script sans `.fari`. Il marche sur
  le même système et le même processeur que le `fari` qui l'a produit.

### Corrections (trouvées en écrivant `--empaqueter`)

- **`arguments()`** rend le script puis ses arguments quel que soit le
  lancement : `fari --shell script.fari a b` y mettait aussi `--shell`.
  Les fils (`fil(…)`) les reçoivent aussi.
- **`attendre(fil)`** attend la fin du fil et rend son résultat (comme
  `attendre_fil`) ; avant, il ne faisait rien et rendait `nul`.
- **`micro_suivre` avec un enregistrement rejoué** (`FARI_MICRO=fichier:…`)
  mesure le temps du fichier : le pas k analyse les échantillons jusqu'à
  k × intervalle, même si la machine est chargée. Le test du micro simulé
  pouvait manquer une note quand la machine était très occupée (vu une
  fois sur une suite complète) ; il passe maintenant même avec tous les
  processeurs saturés.

### Texte

Nouvelle référence : [`TEXTE.md`](TEXTE.md), dont chaque exemple est
vérifié par `tests/texte.rs`.

- **Textes sur plusieurs lignes `"""…"""`** (et `'''…'''`, brut avec
  `r"""…"""`) : les fins de ligne sont gardées, la marge commune est
  retirée, et une ligne vide juste après les guillemets ouvrants ou juste
  avant les fermants ne compte pas ; échappements et `{…}` comme dans les
  autres textes, `\` en fin de ligne joint deux lignes.
- **Échappement `\u{E9}`** : un caractère par son code Unicode.
- **Toute fonction de texte est une méthode** : `t.majuscules()`,
  `t.aligner_droite(10)`, `t.lignes()`… ; pour les regex, dont le motif
  vient en premier, `t.regex_teste(motif)`. Une méthode ou une fonction
  inconnue est signalée avec le nom le plus proche (« Vouliez-vous dire
  « majuscule » ? »), fonctions du programme comprises.
- **`t[i] <- "x"`** sur un texte (comme `t[a..b] <- …`) : le texte est
  refait et rangé dans la variable.
- **Nouvelles fonctions** : `titre` (majuscule à chaque mot),
  `supprimer_prefixe`, `supprimer_suffixe`, `chercher_dernier`,
  `est_lettres`, `est_chiffres`, `est_alphanumerique`, `est_espaces`,
  `est_majuscules`, `est_minuscules`, `est_ascii`, `graphemes` (les
  caractères tels qu'on les voit), `largeur_affichage` (colonnes d'un
  terminal), `unicode_caractere` (le caractère d'un nom Unicode),
  `unicode_point` (`U+00E9`).
- **Ordre alphabétique** : `trier_alphabetique(liste, langue="fr")` et
  `comparer_textes(a, b, langue)` suivent les règles de la langue
  (Unicode CLDR, par ICU) : `["eau", "été", "Zèbre"]` au lieu de l'ordre
  des codes (`["Zèbre", "eau", "été"]`).
- **Encodages** : `lire(chemin, enc)`, `ecrire(chemin, texte, enc)`,
  `ajouter_fichier(chemin, texte, enc)`, `octets(texte, enc)` et
  `octets_vers_texte(o, enc)` en UTF-8 (par défaut), latin-1,
  Windows-1252 et UTF-16 (`"utf-16"`, `"utf-16le"`, `"utf-16be"`). Un
  fichier qui n'est pas dans l'encodage annoncé donne une erreur claire
  au lieu de caractères remplacés ; un caractère qui n'existe pas dans
  l'encodage est une erreur qui le nomme ; la marque d'ordre des octets
  (BOM) est retirée à la lecture.
- **`unicode_nom`** donne le vrai nom du caractère (`LATIN SMALL LETTER E
  WITH ACUTE`, Unicode 17 ; l'ancien résultat `U+00E9` est
  `unicode_point`) et **`unicode_categorie`** la catégorie générale à deux
  lettres (`Lu`, `Ll`, `Nd`, `Sc`…, au lieu de `L`, `N`, `Z`, `P`, `C`).
- **`markdown_vers_html_simple`** produit du HTML correct : texte échappé,
  listes dans `<ul>`/`<ol>`, paragraphes sur plusieurs lignes, blocs de
  code, citations, `**gras**`, `*italique*`, `` `code` ``, liens (plus de
  `<br/>` pour les lignes vides).
- **`texte_envelopper_lignes`** rend la liste des lignes (avant : le même
  texte que `envelopper_texte`).
- **Textes bruts `r"…"` et `r'…'`** : ni échappement ni interpolation,
  pour écrire les motifs de regex sans doubler les `\` ni les `{`
  (`regex_teste(r"\d{3}", x)`).
- **`formater(x, spéc)` et `"{x:spéc}"`** : le mini-langage de format de
  Python (alignement, signe, largeur, séparateurs de milliers, précision,
  types `b c d e f g n o s x %`…). `formater(0.1)` sans spéc garde
  l'affichage habituel.
- **Expressions régulières** : `regex_groupes` (alias `chercher_groupes`)
  rend enfin les groupes (`nul` pour un groupe absent), nouveaux
  `regex_groupes_tous`, `regex_diviser`, `regex_teste`,
  `regex_groupes_nommes` ; `regex_remplacer` accepte une fonction appelée
  avec la correspondance puis ses groupes. Les motifs compilés sont
  gardés en cache.
- **`decoder_html`** suit la norme HTML (les 2231 entités du WHATWG,
  formes sans `;`, références numériques) : `&nbsp;` donne maintenant
  U+00A0. La table est produite par `outils/entites_html.fari`.
- **`formater_nombre`** : le signe des négatifs (`-1 234.50`, plus
  `- 123`), `-0.00` devient `0.00`, séparateur vide ou de plusieurs
  caractères, grands entiers exacts.

### Octets et téléchargements

- **`telecharger(url, chemin)`** enregistre la réponse telle quelle,
  octet pour octet, dans un fichier (archive, image, texte dans un autre
  encodage) et rend le nombre d'octets écrits ; le fichier n'apparaît
  qu'une fois complet (un téléchargement interrompu ne laisse pas de
  fichier tronqué). `telecharger(url)` rend toujours le texte de la page.
- **`telecharger_octets(url)`** : la réponse en octets.
- **Des octets s'indexent comme une liste** : `o[1]` (un nombre de 0 à
  255), `o[a..b]` et `o[a..b pas n]` (des octets), `por cadhuna x in o`.
- **Erreurs HTTP en français** (`http_get`, `http_post`, `telecharger…`) :
  « le serveur a répondu 404 (introuvable) pour https://… » au lieu de
  `http status: 404`.

### Outils

- **`outils/telecharger_sources.fari`** télécharge toutes les sources
  publiques des tables de Fari (chimie, astronomie, entités HTML), rangées
  comme les autres outils les attendent, et reprend là où il s'était
  arrêté. Vérifié : les quatre tables refaites à partir des sources
  téléchargées le 22/12/2026 sont identiques à l'octet à celles du dépôt.
  La liste des noms d'étoiles de l'UAI, partie de son adresse à
  Rochester, est prise à défaut dans sa copie d'archive.org (même
  fichier).
- **Plus de Python dans le dépôt** : les trois outils qui produisent les
  données de la science sont réécrits en Fari
  (`outils/donnees_chimie.fari`, `outils/tables_chimie.fari`,
  `outils/donnees_astronomie.fari`). Ils produisent exactement les mêmes
  fichiers que les anciens scripts Python (vérifié à l'octet près, sauf
  la ligne qui nomme l'outil).

### Corrections

- **Texte** (trouvé en écrivant `TEXTE.md`) :
  - `encoder_url` encode les octets UTF-8 (`é` → `%C3%A9` ; avant, `é`
    restait tel quel et `€` devenait `%20AC`) et `decoder_url` les relit
    en UTF-8 (`%C3%A9` donnait `Ã©`) ; `encoder_url(t, garder)` laisse
    les caractères de `garder` (`"/"` pour un chemin).
  - `chiffre_cesar` avec un décalage négatif arrêtait Fari ; il déchiffre
    maintenant (et un décalage au-delà de 26 fait le tour).
  - `aligner_droite`, `aligner_gauche`, `centrer` et `.rembourrer` avec
    une largeur négative réclamaient une mémoire sans fin.
  - `texte_dedenter` indentait au lieu de retirer la marge commune ;
    `texte_indenter` laisse les lignes vides vides.
  - `envelopper_texte` comptait les octets (un texte accentué était coupé
    trop tôt) ; il garde aussi les paragraphes.
  - `en_binaire(-5)` donnait 64 chiffres (complément à deux) : `-101` ;
    `en_binaire`, `en_octal`, `en_hexadecimal`, `compter_bits` acceptent
    les grands entiers ; `depuis_binaire`, `depuis_octal`,
    `depuis_hexadecimal` acceptent un signe, le préfixe (`0b`, `0o`,
    `0x`), des `_`, et rendent un grand entier au besoin.
  - `remplacer(t, a, b, n)` remplaçait à nouveau dans ce qu'il venait de
    mettre (`remplacer("aaa", "a", "aa", 2)`) ; `diviser(t, "")` donne les
    caractères ; `diviser(t, nul, n)` coupe aux espaces.
  - `tronquer(t, n)` ne dépasse plus `n` caractères quand `n` est plus
    petit que la suite (`...`).
  - `palindrome` et `anagramme` ignorent les accents (« Ésope reste ici
    et se repose ») ; `sans_accents` retire tous les signes qui se
    combinent, pas seulement ceux de U+0300 à U+036F.
  - `.est_numerique()` refuse `inf` et `nan` ; `email_analyser` suit la
    règle des formulaires HTML pour `valide` (avant : vrai dès qu'il y
    avait un `@`) ; `formater_duree` accepte les réels (arrondis) et les
    durées négatives.
- **Exemple de l'instrument en direct** (`MUSIQUE.md`) : l'enregistrement
  est mesuré en temps réel, si bien que sur une machine très chargée sa
  durée passait de 0.8 s à 0.9 s et le test de la référence échouait.
  L'exemple range maintenant l'enregistrement sur les noires avec
  `quantifier` : le résultat est le même jusqu'à 0,2 s de retard.
- **Exemple de `separation_angulaire`** (`ASTRONOMIE.md`) : sans date,
  la séparation est celle du jour (positions apparentes), et l'exemple
  ne donnait le résultat écrit que le jour où il a été écrit. Il donne
  maintenant sa date. C'était le seul exemple des références qui
  dépendait du jour (vérifié en décalant l'horloge de 400 jours).

## 2.31.0 (2026-12-18) — Science

Premier volet : les grandeurs physiques. Référence : [`SCIENCE.md`](SCIENCE.md),
exemples : [`exemples/science/`](exemples/science/).

- **Unités dans le code** : une unité suit un nombre, séparée par une
  espace (`30 km/h`, `9.81 m/s²`, `4186 J/(kg·K)`, `-40 °C`, `20°C`,
  `5 minutes`, `15 %`, `3 ‰`, `30′`). Environ 90 unités (SI, admises,
  anglo-saxonnes, astronomie, chimie, angles, rapports) et tous les
  préfixes de `q` à `Q`. `15 %` est un pourcentage quand rien ne le suit
  (fin de ligne, `)`, `,`…) ; `a % b` reste le reste de la division.
  Un nom seul après un nombre n'avait pas de sens : aucun programme
  existant ne change (`30°`, `2x`, `5 in liste` gardent leur sens).
- **Conversions** : `v en km/h` (opérateur), `.en("…")`, `convertir`,
  `en_si` / `.si`, `simplifier` (kg·m/s² → N), `prefixe` (0.0047 F →
  4.7 mF). Dimensions vérifiées : `5 m + 3 s` et `5 m en s` sont des
  erreurs qui nomment les grandeurs en jeu.
- **Calculs** : unités combinées et fondues (`100 km / 2 h` = 50 km/h,
  `2 km * 300 m` = 0.6 km²), sans dimension → nombre (`1 km / 1 m`),
  puissances et racines d'unités, comparaisons entre unités, angles gardés
  ou retirés selon la physique (ω·r en m/s, ω·t en rad), hertz = tour par
  seconde (`50 Hz en rad/s`).
- **Températures repérées** (°C, °F) : conversions avec décalage, repère ±
  écart, différence de deux repères en K ; additionner deux repères ou en
  multiplier un est une erreur qui explique quoi faire (PV = nRT).
- **Mesures et incertitudes** : `9.81 ± 0.02 m/s²` (ou `+/-`), `mesure(…)` ;
  propagation au premier ordre par composantes (GUM), corrélations
  exactes (`x - x` vaut 0 ± 0) ; affichage à deux chiffres significatifs ;
  `incertitude_type_a`, `incertitude_type_b`, `mesure_graduee`,
  `incertitude_elargie`, `ecart_normalise`, `compatibles`,
  `bilan_incertitudes`, `chiffres_significatifs`.
- **Constantes** : `constante("G")`, `constante("vitesse de la lumière")`,
  `constantes()` — 47 constantes CODATA 2022 (vérifiées sur la table du
  NIST) et astronomiques (UAI) ; les masses du Soleil, de la Terre et de
  la Lune, tirées de GM/G, sont corrélées à G.
- **Fonctions mathématiques** avec unités et incertitudes : racines,
  puissances, trigonométrie (angles), `exp`/`ln`/`log` (sans dimension),
  `hypot`, `atan2`, arrondis, `min`/`max`/`somme`/`moyenne`/`mediane`/
  `ecart_type`/`variance`, `attendre(0.5 s)`.
- **Lecture de textes** : `grandeur("9,81 ± 0,02 m/s²")`,
  `grandeur("6.02×10²³ mol⁻¹")`, unités en toutes lettres
  (« kilomètre par heure »).

Deuxième volet : la chimie. Référence : [`CHIMIE.md`](CHIMIE.md), exemples :
[`exemples/chimie/`](exemples/chimie/).

- **Éléments** : `element("Fe")` (symbole, nom français ou anglais, numéro
  atomique) et ses propriétés (masse molaire IUPAC, place dans le tableau,
  configuration électronique, électronégativité, rayon, ionisation,
  affinité, nombres d'oxydation, état, fusion, ébullition, masse
  volumique, découverte, isotopes) ; `elements({critères})`,
  `tableau_periodique()`, `fiche(…)`, `configuration_electronique`
  (exceptions de Klechkowski et ions compris).
- **Espèces** : formules (`H2SO4`, `Ca(OH)2`, `CuSO4·5H2O`, `[Fe(CN)6]4-`,
  `SO4^2-`, `Fe3+`, `D2O`, `¹³CO2`, états `(s)`, `(l)`, `(g)`, `(aq)`),
  noms dans les deux sens (`nom("Fe2(SO4)3")` → « sulfate de fer(III) »,
  `espece("dioxyde de soufre")`), SMILES (`smiles("CCO")`), masse molaire
  (incertitudes de l'IUPAC propagées sur demande), composition massique,
  formules brute et empirique, insaturations, nombres d'oxydation.
- **Quantités et solutions** : `quantite`, `masse`, `nombre_entites`,
  `concentration`, `concentration_massique`, `preparer` (masse à peser,
  pureté, volume d'un liquide), `dilution`, `facteur_dilution`,
  `gaz_parfait` (la grandeur manquante parmi P, V, n, T),
  `volume_molaire`. Le cas est reconnu aux unités des arguments.
- **Réactions** : `reaction`, `equilibrer` (calcul exact en fractions, y
  compris les ions et les électrons ; coefficients écrits gardés),
  `est_equilibree`, loi de Hess (`r1 - r2`, `2 * r`), `avancement`,
  `tableau_avancement`, `rendement`.
- **Thermochimie** : `enthalpie_formation`, `entropie_molaire`,
  `enthalpie_libre_formation`, `reaction_formation`, `enthalpie_reaction`,
  `entropie_reaction`, `enthalpie_libre_reaction` (à toute température),
  `constante_equilibre`, `temperature_inversion`, `quotient_reaction`,
  `sens_evolution` ; 325 corps (valeurs clés du CODATA avec leurs
  incertitudes, NIST-JANAF, NIST WebBook).
- **Acides et bases** : `ph` d'une solution ou de n'importe quel mélange,
  par l'électroneutralité exacte (sels séparés en ions, polyacides, acides
  inconnus par leur pKa) ; `pka`, `ka`, `pkb`, `poh`, `distribution`,
  `predominance`, `diagramme_predominance`, `concentration_h3o` ;
  `titrage` (courbe, équivalences, pH de demi-équivalence, indicateurs) ;
  21 indicateurs colorés.
- **Solubilité** : `ksp`, `solubilite` (avec ion commun), `precipite`.
- **Oxydoréduction** : 344 potentiels standard ; `couple`,
  `potentiel_standard`, `demi_equation` (construite en milieu acide ou
  basique pour un couple absent de la table), `equation_redox`, `pile`
  (pôles, f.é.m., équation, constante), `potentiel` (formule de Nernst).
- **Cinétique** : `cinetique` (ordres 0, 1, 2), `temps_demi_reaction`,
  `arrhenius`, `energie_activation`, `ordre_reaction` (ajustement de
  mesures).
- **Radioactivité** : 3 558 noyaux et 607 isomères (NUBASE2020) ;
  `nucleide("C-14")`, `isotopes`, `demi_vie`, `desintegration` (équation
  ᴬ_Z X et énergie libérée), `chaine_desintegration`, `energie_liaison`,
  `constante_radioactive`, `decroissance`, `activite`, `datation`.
- Les tables sont produites par `outils/donnees_chimie.py` et
  `outils/tables_chimie.py` (aujourd'hui en Fari), sources citées dans `CHIMIE.md`.
- `pile`, `noyau` et `equation` gardent leur sens : `pile("Zn2+/Zn",
  "Cu2+/Cu")` est une pile électrochimique, `pile()` reste la structure de
  données.

Troisième volet : la physique. Référence : [`PHYSIQUE.md`](PHYSIQUE.md),
exemples : [`exemples/physique/`](exemples/physique/).

- **Mécanique** : `poids`, `energie_cinetique`, `energie_potentielle`,
  `energie_elastique`, `quantite_mouvement`, `travail`,
  `force_centripete`, `chute_libre`, `projectile`, `periode_pendule`
  (exacte à toute amplitude, par l'intégrale elliptique),
  `periode_ressort`, `choc` (frontal, élastique ou non).
- **Gravitation** : `force_gravitation`, `champ_gravitation`,
  `vitesse_orbitale`, `periode_orbitale`, `vitesse_liberation`.
- **Fluides** : `pression_hydrostatique`, `poussee_archimede`, `reynolds`.
- **Électricité** : `loi_ohm` et `puissance_electrique` (la grandeur
  manquante d'après les unités), `serie` et `parallele` (résistances,
  bobines, condensateurs), `resistance_fil` (résistivité et température),
  `circuit_rc`, `circuit_rl`, `circuit_rlc`, `force_coulomb`,
  `champ_electrique`, `energie_condensateur`, `energie_bobine`.
- **Circuits** : `circuit(composants, {"frequence": f})` résout un circuit
  linéaire par l'analyse nodale modifiée (comme SPICE) : résistances,
  condensateurs, bobines, sources de tension et de courant, en continu ou
  en régime sinusoïdal (amplitudes et phases) ; potentiels, tensions,
  courants et puissances.
- **Optique** : `lentille` (conjugaison, grandissement, nature de
  l'image), `vergence`, `refraction`, `angle_limite`, `interfrange`,
  `diffraction`, `reseau`, `energie_photon`, `couleur_lumiere`,
  `effet_photoelectrique`.
- **Ondes et son** : `vitesse_son`, `doppler`, `niveau_sonore`,
  `intensite_sonore`, `somme_niveaux`, `frequences_corde`, `battements`.
- **Thermique** : `chaleur`, `chaleur_latente`, `changement_etat`,
  `equilibre_thermique`, `rendement_carnot`, `flux_thermique`,
  `rayonnement` (Stefan-Boltzmann), `loi_wien`.
- **Relativité** : `facteur_lorentz`, `dilatation_temps`,
  `contraction_longueur`, `energie_masse`, `energie_relativiste`,
  `addition_vitesses`. **Physique atomique** : `de_broglie`,
  `niveau_hydrogene`, `raie_hydrogene`, `serie_hydrogene`.
- **Matériaux** : une soixantaine de matériaux (masse volumique, capacité
  thermique, conductivité thermique, résistivité et coefficient de
  température, indice de réfraction, vitesse du son, changements d'état) :
  `materiau`, `materiaux`, `masse_volumique`, `capacite_thermique_massique`,
  `conductivite_thermique`, `resistivite`, `indice_refraction`.
- **Simulations** : `simulation({…})`, `s.corps`, `s.ressort`, `s.lien`
  (tiges rigides, tensions calculées par multiplicateurs de Lagrange),
  `s.sol`, `s.boite`, `s.force` (forces écrites en Fari), `s.avancer`
  (Runge-Kutta adaptatif de Dormand-Prince ; arrêt sur un événement, situé
  par dichotomie), pesanteur, gravitation mutuelle, forces de Coulomb et
  de Lorentz, frottements fluides, chocs ; `s.energie()`, trajectoires ;
  `s.animer()` montre la simulation dans une fenêtre (moteur des jeux).
- Unités ajoutées : `dB` (niveau, étiquette) et `δ` (dioptrie).
- `collision` reste la fonction des jeux ; le choc de deux masses est
  `choc`. `avancer`, `corps`, `sol`, `force`… ne concernent une simulation
  qu'appelés sur elle.

Quatrième volet : la biologie. Référence : [`BIOLOGIE.md`](BIOLOGIE.md),
exemples : [`exemples/biologie/`](exemples/biologie/).

- **Séquences** : `adn`, `arn`, `proteine`, `sequence` (codes de l'IUPAC),
  `complement`, `complement_inverse`, `transcrire` (brin codant ou
  matrice), `retrotranscrire`, `traduire` (codes génétiques du NCBI 1, 2,
  4, 11 ; cadre ; arrêt au stop), `cadres_lecture`, `orfs` (deux brins),
  `codons`, `code_genetique`, `gc`, `composition`, `chercher_motif`
  (jokers IUPAC), `enzymes_restriction`, `sites_restriction`, `digerer`
  (linéaire ou circulaire), `temperature_fusion` (plus proches voisins de
  SantaLucia avec correction de sel, ou règle de Wallace), `mutations`
  (transitions, transversions), `effet_mutation` (silencieuse, faux-sens,
  non-sens, décalage), `lire_fasta`, `ecrire_fasta`.
- **Alignements** : `aligner` global (Needleman-Wunsch) ou local
  (Smith-Waterman), pénalités de trou affines (Gotoh), BLOSUM62 pour les
  protéines.
- **Protéines** : masse molaire et formule chimique (les fonctions de
  chimie acceptent une séquence), `point_isoelectrique`,
  `charge_proteine`, `hydropathie` (GRAVY), `profil_hydropathie`,
  `coefficient_extinction`, `acide_amine`, `acides_amines`.
- **Génétique** : `croisement` (plusieurs gènes, codominance, gènes liés
  à l'X ; génotypes, phénotypes, rapport comme 9:3:3:1), `echiquier`,
  `hardy_weinberg` (fréquences, ou effectifs avec test), `test_khi2`.
- **Populations et épidémies** : `croissance_exponentielle`,
  `croissance_logistique`, `temps_doublement`, `lotka_volterra`,
  `modele_sir` (R0, pic, personnes touchées).
- **Enzymes** : `michaelis_menten`, `ajuster_michaelis_menten`.
- `transcrire` reste la transcription musicale d'un enregistrement ; il ne
  transcrit l'ADN que pour une séquence ou un texte fait de bases.

Cinquième volet : l'astronomie. Référence : [`ASTRONOMIE.md`](ASTRONOMIE.md),
exemples : [`exemples/astronomie/`](exemples/astronomie/).

- **Temps** : dates en texte (`"2026-08-12 18:30"`, ISO, décalages,
  fuseaux), `jour_julien`, `date_julienne` (calendriers grégorien et
  julien), `delta_t` (IERS, NASA), `temps_sideral`, `equation_du_temps`.
  Sans lieu, l'heure est universelle ; avec une ville, c'est la sienne
  (heure d'été comprise) ; option `"fuseau"` (`"Europe/Paris"`,
  `"+02:00"`, `"local"`…).
- **Lieux** : 148 villes et leurs fuseaux, `lieu(latitude, longitude)`,
  angles en degrés, en texte (`"48°51′N"`, `"6h45m08.9s"`) ou exacts
  (`π/4`).
- **Coordonnées** : `hms`, `dms`, `angle`, `vers_horizontales`,
  `depuis_horizontales`, écliptiques, galactiques, `precession`,
  `separation_angulaire`, `refraction_atmospherique`, `masse_air`.
- **Catalogue** : `astre`, `planete`, `planetes`, `etoile` (2 896 étoiles
  du catalogue Bright Star : noms français et de l'UAI, désignations de
  Bayer et de Flamsteed, numéros HR), `etoiles`, `messier`,
  `objets_messier`, `constellation` (les 88, et celle d'une position),
  `constellations`.
- **Positions** : `position(astre, date, lieu)` pour le Soleil, la Lune,
  les planètes, Pluton, les comètes et astéroïdes (éléments d'orbite
  elliptiques, paraboliques ou hyperboliques), les étoiles et les objets de
  Messier : coordonnées apparentes, constellation, distance, magnitude,
  élongation, phase, diamètre, azimut et hauteur. VSOP87 et ELP-2000 :
  moins de 2″ d'écart avec les éphémérides du JPL.
- **Levers et couchers** : `ephemerides`, `heure_lever`, `heure_passage`
  (`culmination`), `heure_coucher`, `crepuscules`, `duree_du_jour` (nuits
  et jours polaires, astres circumpolaires) ; à la minute près de l'USNO.
- **Saisons, Lune, éclipses** : `saisons`, `phase_lune`, `phases_lune`,
  `prochaine_phase`, `eclipses`, `prochaine_eclipse`, `eclipse_locale`
  (début, maximum, fin, part cachée, durée de la totalité) — vérifiées sur
  le catalogue de la NASA ; `almanach` (oppositions, conjonctions,
  élongations, périgées, périhélie).
- **Carte du ciel** : `carte_du_ciel(date, lieu)` écrit une image SVG du
  ciel visible.
- **Astrophysique** : `magnitude_absolue`, `magnitude_apparente`,
  `distance_module`, `distance_parallaxe`, `somme_magnitudes`,
  `rapport_flux`, `luminosite_etoile`, `rayon_etoile`,
  `duree_vie_etoile`, `zone_habitable`, `temperature_equilibre`,
  `rayon_schwarzschild`, `limite_roche`, `sphere_hill`,
  `demi_grand_axe`, `transfert_hohmann`, `equation_fusee`,
  `decalage_spectral`, `vitesse_radiale`, `loi_hubble`,
  `distance_hubble`, `cosmologie`, `age_univers`.
- Données reprises, avec leurs licences : VSOP87 (IMCCE), tables de
  *Astronomical Algorithms* de Jean Meeus (transcrites de la
  bibliothèque `meeus` de Sonia Keys, MIT), magnitudes des planètes de
  Mallama et Hilton (d'après Skyfield, MIT), catalogue Bright Star, limites
  des constellations (CDS VI/42), noms d'étoiles de l'UAI (WGSN), NGC
  2000 (CDS VII/118), GeoNames (CC BY 4.0), IERS, JPL et NASA.
- Les grands réels s'affichent sans bruit : `2461222.916667`, plus
  `2461222.9166669999`.

Sixième volet : les données d'expériences. Référence :
[`DONNEES.md`](DONNEES.md), exemples : [`exemples/donnees/`](exemples/donnees/).

- **Tableaux de mesures** : `tableau` (colonnes ou lignes ; options
  `"unites"` et `"incertitudes"`), colonnes de grandeurs, de mesures ou de
  textes, cases vides (`nul`). `t["x"]`, `t[2]`, `t.colonnes`,
  `por cadhuna ligne in t`, `t["v"] <- …` ; `ajouter_colonne` (liste ou
  fonction de la ligne, incertitudes propagées avec leurs corrélations),
  `ajouter_ligne`, `retirer_colonne`, `renommer_colonne`, `trier`,
  `filtrer`, `sans_lignes`, `longueur`, `t.copie()`.
- **Fichiers** : `lire_mesures` lit les CSV des tableurs et des
  enregistreurs (unités dans l'en-tête `t (s)`, `x [mm]`, `v/(m/s)` ;
  colonnes `u(x)` ou `Δx` ; cases `1.23 ± 0.02` ; séparateur et virgule
  décimale devinés) ; `ecrire_mesures` les écrit pour qu'ils se relisent
  tels quels.
- **Ajustements** : `ajuster(xs, ys, modèle, options)` — affine,
  linéaire, polynômes, exponentielle, décroissance, puissance,
  logarithme, gaussienne, lorentzienne, sinusoïde, logistique, une
  fonction Fari ou une expression. Moindres carrés pondérés par les
  incertitudes (Levenberg-Marquardt), incertitudes sur x par la variance
  effective, valeurs de départ trouvées seules. Paramètres avec leurs
  unités, et corrélés entre eux dans les calculs ; χ², ddl, probabilité,
  R², résidus, covariance, corrélation, formule, verdict. `predire(aj, x)`
  avec son incertitude.
- **Figures** : `tracer_ajustement` (barres d'erreur, modèle, bande
  d'incertitude), `courbe_ajustement`, `tracer_residus`, `tracer_mesures` ;
  `nuage` accepte des grandeurs et des mesures (barres d'erreur, unités
  sur les axes, options `"erreurs_x"`, `"erreurs_y"`) ; toutes les figures
  ont des échelles logarithmiques (`"echelle_x"`, `"echelle_y"`).
- **Statistiques** : `resume`, `moyenne_ponderee` (facteur de Birge),
  `valeurs_aberrantes` et `sans_aberrantes` (Grubbs, Chauvenet, Tukey),
  `test_student` (Welch, apparié, face à une valeur),
  `intervalle_confiance`.
- **Signaux** : `deriver_donnees`, `integrer_donnees`,
  `aire_sous_courbe`, `interpoler_donnees` (linéaire, spline), `lisser`
  (moyenne glissante, médiane, Savitzky-Golay), `spectre`,
  `frequence_dominante`, `pics`, `periode_signal`, `frequence_signal` —
  incertitudes et unités propagées.

Septième volet : les capteurs. Référence : [`CAPTEURS.md`](CAPTEURS.md),
exemples : [`exemples/capteurs/`](exemples/capteurs/).

- **Cartes Arduino** pilotées en Firmata (croquis StandardFirmata), sans
  code à écrire pour la carte : `arduino()` (port trouvé seul),
  `allumer`, `eteindre`, `ecrire_numerique`, `ecrire_pwm` (`25 %`),
  `ecrire_tension`, `servo` (`90` ou `90°`), `lire_numerique` (résistance
  de tirage), `lire_analogique`, `lire_tension` (avec l'incertitude de
  quantification, et la dispersion de plusieurs mesures),
  `mode_broche`, `tension_reference`, `intervalle_echantillonnage`, bus
  I2C (`i2c_ecrire`, `i2c_lire`) ; broches `13`, `"D13"`, `"A0"` ;
  `carte.broches`, `carte.journal` des sorties écrites.
- **Carte et port simulés** pour apprendre et vérifier un programme sans
  matériel : `carte_simulee()` (un Uno ; `simuler(carte, broche, f)`,
  entrées fonctions du temps ; `simuler_i2c`) ; `port_serie("simule")`
  qui envoie les lignes d'une fonction, ou renvoie ce qu'on lui écrit.
- **Ports série** par les appels du système, sans bibliothèque C :
  `ports_serie`, `trouver_arduino`, `port_serie`, `lire_ligne`,
  `lire_lignes`, `ecrire`, `ecrire_ligne`, `vider`, `fermer` ; messages
  clairs (groupe « dialout », port occupé, carte débranchée).
- **`lire_valeurs`** lit les lignes des appareils : `23.5,40`,
  `T=23.5;H=40`, `T:23.5 H:40` (traceur série d'Arduino),
  `temp: 23.5 °C`, `9.81 ± 0.02 m/s²`, `nan`.
- **Capteurs de l'ordinateur** : `capteurs_systeme`, `lire_capteur`
  (batterie, secteur, températures, et selon la machine accéléromètre,
  gyroscope, boussole, lumière ambiante).
- **Acquisition** : `acquerir(source, options)` — une fonction, une carte
  (entrées mesurées par la carte et horodatées, sans perte), un port série
  (lu en parallèle ; une ligne d'en-tête nomme les colonnes) ou des
  capteurs de l'ordinateur — jusqu'à une durée, un nombre de mesures ou
  une condition ; temps simulé pour les appareils simulés ; fichier CSV
  écrit au fur et à mesure ; courbe en direct dans une fenêtre (dernières
  valeurs en titre, fenêtre glissante) ou dans un fichier ; résultat en
  tableau de mesures.
- **Capteurs usuels** : `thermistance` (modèle β ou Steinhart-Hart),
  `resistance_diviseur`, `temperature_lm35`, `temperature_tmp36`,
  incertitudes propagées.
- La **légende** d'une figure se place dans le coin où elle cache le
  moins de points.

Les cartes et les ports série sont vérifiés avec une carte Firmata factice
reliée par un pseudo-terminal ; l'essai sur une vraie carte Arduino reste
à faire.

### Corrections

- **`:charger`** : le message « chargé » n'est plus affiché quand l'analyse
  ou l'exécution du fichier échoue ; l'erreur nomme alors le fichier.
- **Nom du fichier dans les erreurs** : `fari script.fari` indique le
  fichier dans les erreurs de syntaxe et d'exécution (`[script.fari] Ligne N`).
  Une erreur venue d'un module importé garde le nom de ce module.
- **Afficher une cellule depuis un fil** que `modifier()` attend donne
  toujours `Cellule(<en modification>)`, quel que soit l'ordre des fils.
  Si le fil essayait d'afficher la cellule avant que `modifier()` se mette
  à l'attendre, c'est `attendre_fil` qui signalait un interblocage (vu par
  la CI de GitHub, plus rapide que le Chromebook). L'affichage réessaie
  désormais au lieu de s'inscrire comme une attente.

## 2.30.2 (2026-12-17) — Installer et mettre à jour sans compiler

- **Programmes prêts à l'emploi** : à chaque release, GitHub compile Fari
  pour Linux (`x86_64` et `aarch64`) et joint à la release
  `fari-linux-<arch>.tar.gz` et son empreinte `.sha256`
  (`.github/workflows/release.yml`). Compilés sur Ubuntu 22.04, ils
  tournent sur les Linux de 2022 et plus récents (glibc 2.35). Le README
  explique l'installation sans Rust.
- **`fari --mettre-a-jour`** (ou `--update`) : lit la dernière release,
  télécharge l'archive de la machine, vérifie son empreinte SHA-256, lance
  le nouveau programme pour vérifier sa version, puis le met à la place de
  l'ancien d'un seul coup (jamais de programme à moitié écrit). Messages
  clairs si c'est déjà à jour, si le programme n'est pas encore prêt, si le
  dossier est protégé (`sudo`) ou si Fari a été compilé depuis son code
  (`git pull` puis `cargo build --release`, sans rien remplacer). Fari ne
  contacte GitHub que lorsque l'on tape cette commande.

## 2.30.1 (2026-12-17) — Volume des fichiers, options vérifiées

### Ajouts

- `enregistrer(m, "air.wav", {"volume": 0.5})` : le volume vaut aussi pour
  les fichiers WAV, FLAC et OGG, et pour `son_de`. Il s'applique avant le
  plafond : même au-dessus de 1, le fichier ne sature pas. Sans l'option,
  le son enregistré est exactement celui de la 2.30.0.
- Dans les fonctions de musique, une option qui n'existe pas est une erreur,
  avec la liste des options et le nom le plus proche, au lieu d'être ignorée
  sans rien dire : `jouer(m, {"volum": 0.5})` → « Vouliez-vous dire
  « volume » ? ». Vaut aussi pour les réglages d'effets et de synthés, et
  pour une option sans effet sur le format demandé (`volume` sur un `.mid`).

### Corrections

- `morceau({…plusieurs pistes…}, {"volume": 0.5})` : `volume`, `pan`,
  `muette`, `cle` et `effets` étaient ignorés pour les pistes données par un
  texte ou un morceau.
- `metronome(90, {"mesure": "3/4"})` : les options étaient ignorées sans le
  nombre de mesures.
- Partitions : `{"pistes": 1}` est bien la première piste ; les numéros
  partaient de 0, contrairement à `regler_piste` et au reste de Fari.
- Méthode mal écrite sur une valeur musicale : la suggestion s'affichait en
  double (« Vouliez-vous dire « Vouliez-vous dire… »).

### À savoir

- Un programme qui passait une option inconnue, jusqu'ici sans effet,
  s'arrête maintenant sur cette ligne : corriger le nom ou retirer l'option.

## 2.30.0 (2026-12-17) — Musique

Fari parle musique : théorie, composition, synthèse, partitions, fichiers
et jeu en direct (clavier, clavier MIDI, micro). Référence complète :
[`MUSIQUE.md`](MUSIQUE.md) ; huit exemples dans
[`exemples/musique/`](exemples/musique/). 116 fonctions, sans
bibliothèque C ni fichier de sons extérieur.

### Théorie

- **Notes** : `note("la3")`, `"do#3"`, `C4`, `note(60)` ; convention
  française (`do3` = do central, `la3` = 440 Hz). Attributs `nom`,
  `octave`, `midi`, `frequence`, `classe`, `cents` ;
  `note_de_frequence(445)` → `la3+19.56c`, `enharmonique`, `enharmonies`.
- **Intervalles** : `note("sol3") - note("do3")` → quinte juste,
  `note + intervalle("3m")`, somme, produit, `renverse`, `simple`,
  `consonance`.
- **Accords** : `accord("Fa#m7b5")`, 38 types, symboles français et
  anglais, renversements (`Do/Mi`), `identifier_accord`.
- **Gammes et modes** : 39 gammes (modes, pentatoniques, blues, bebop,
  gammes du monde), `armure`, `relative`, `homonyme`, `mode_gamme`,
  `degre`, cycle des quintes.
- **Harmonie** : `accords_de(gamme)`, `progression("ii V I", ton)`, 16
  progressions nommées, `chiffrage` en degrés romains.
- **Accord du monde** : `diapason(415)`, huit tempéraments (`juste`,
  `pythagoricien`, `mesotonique`, `werckmeister`…),
  `notation_anglaise(vrai)`.

### Composer

- **Notation compacte** : `morceau("tempo:96 mesure:3/4 mf sol3:1 la si |
  do4:2 …")` — durées collantes (`:2`, `:c`, `:n.`), octave au plus près,
  accords `[do mi sol]` ou `[Sol7]`, nolets `3(…)`, groupes `(…)*4`,
  liaisons, barres vérifiées (anacrouse admise), reprises et fins
  alternatives, nuances et soufflets, articulations, voix `//`, réglages
  en cours de route. `notation(m)` réécrit un morceau dans ce texte.
- **Fonctions** : pistes nommées par un dictionnaire, `accords` (douze
  styles d'accompagnement), `batterie` (seize styles, motifs `x..x`,
  notation), `rythme`, `superposer`, `enchainer`, `+`, `* n`,
  `ajouter_note`, `ajouter_piste`, `regler_piste`, `paroles`.
- **Transformations** : `transposer`, `retrograde`, `miroir`, `etirer`,
  `extraire`, `quantifier`, `humaniser`, `swing`, `arpeger`, `canon`,
  `nuance`, `decaler`.
- **Analyser, harmoniser, improviser** : `analyser_morceau` (tonalité
  probable, ambitus, accords et chiffrage), `harmoniser` une mélodie,
  `improviser` sur une gamme ou une grille (reproductible avec `graine`).

### Instruments et son

- Les 128 instruments General MIDI et une batterie, **synthétisés par
  Fari** (cordes pincées et piano par modèles physiques, FM, orgue
  additif, synthèse soustractive) ; synthés sur mesure
  (oscillateurs, enveloppe, filtre, unisson, vibrato) ; échantillons WAV
  et banques SoundFont `.sf2`.
- Quinze effets (réverbération, écho, chorus, flanger, phaser,
  saturation, compresseur, filtre, wah, égaliseur, trémolo, panoramique
  automatique, bitcrusher, limiteur, gain) par piste ou sur tout le
  morceau.
- `jouer`, `son_de`, `metronome` ; sans carte son, `jouer` attend le
  temps du morceau en silence.
- Niveau automatique : un instrument seul s'entend aussi bien qu'un
  ensemble, sans toucher aux nuances ni aux volumes choisis
  (`{"normaliser": faux}` pour l'éviter) ; plafond sans distorsion.
- Curseur de volume dans les fenêtres du piano et de la partition.

### Partitions

- Gravure par Fari : clés de sol, fa, ut et percussions, armures,
  chiffrages (avec changements), ligatures selon la mesure, nolets,
  liaisons, accords, voix, grande portée de piano (les voix `//` vont à
  leur main), batterie, nuances et soufflets, articulations, paroles,
  symboles d'accords, reprises, coupure en lignes équilibrées.
- Fenêtre (défilement, zoom, écoute avec curseur, `S` pour l'image),
  PNG et SVG (`enregistrer(m, "air.png")`, pages A4 ou lettre).

### Fichiers

- Écrire et relire MIDI, ABC, LilyPond, MusicXML (`.musicxml`, `.mxl`)
  et la notation Fari (`.txt`) ; écrire WAV, FLAC et OGG Vorbis (rendu du
  morceau) ; relire WAV, FLAC, OGG ou MP3 en transcrivant la mélodie.

### En direct

- `instrument_direct` : appuyer, relâcher, pédale ; ce qui est joué est
  enregistré en morceau.
- `boucle` : des boucles qui restent en mesure et se remplacent pendant
  qu'elles jouent (*live coding*).
- `piano()` : le clavier de l'ordinateur devient un piano (position
  physique des touches, AZERTY, QWERTY ou QWERTZ devinés), souris,
  pédale, octave et force aux flèches ; rend le morceau joué.
- `clavier_midi`, `midi_ecouter`, `midi_entrees` : clavier MIDI USB
  (notes, pédale, contrôleurs, molette de hauteur).

### Micro et analyse du son

- Capture du micro par PulseAudio ou ALSA, en Rust : `micro_enregistrer`
  (attend le premier son, s'arrête au silence), `micro_note`,
  `micro_frequence`, `micro_niveau`, `micro_tempo`, `micro_transcrire`.
- `micro_suivre(f)` : appelle `f` toutes les 50 ms avec le niveau, la
  note, l'écart en cents, `attaque` et `nouvelle_note`.
- `accordeur()` : accordeur chromatique ou par instrument (guitare,
  basse, ukulélé, violon, alto, violoncelle, contrebasse, mandoline,
  banjo), aiguille en cents et trace de la hauteur.
- Analyse d'un son, d'un fichier ou d'un morceau : `hauteur_son`,
  `frequence_son`, `attaques_son` (débuts de notes et coups, sans fausse
  attaque sur le souffle ou le trémolo d'un son tenu), `tempo_son`,
  `tonalite_son`, `spectre_son`, `niveau_son`, `analyser_son`.
- `transcrire` : une mélodie enregistrée devient un morceau (hauteurs
  par YIN, notes rejouées, cordes qu'on laisse sonner, réverbération
  ignorée, rythme sur une grille de doubles croches).
- Pour essayer sans matériel : `FARI_MICRO=fichier:chant.wav`,
  `FARI_MIDI_ENTREE=fichier:notes.bin`.

### Changé

- `FARI_JEU_SANS_FENETRE=1` vaut aussi pour les fenêtres de dessin
  (courbes, partitions, piano, accordeur) : quelques images sont
  dessinées sans rien ouvrir.
- Le moteur de son des jeux joue aussi des sons calculés au fur et à
  mesure (morceaux longs, instruments en direct) et sait capter un micro.
- Dépendances : `flacenc` et `vorbis-enc` (encodeurs en Rust).

### Tests

- `tests/musique.rs` : 13 tests de bout en bout (théorie, notation,
  fichiers aller-retour, audio, transcription, partitions, effets, micro
  et clavier MIDI simulés, chaque exemple de `exemples/musique/`, et
  chaque exemple annoté de `MUSIQUE.md` comparé à sa sortie réelle).
- Tests unitaires dans `src/musique/` (notation, harmonie, synthèse,
  formats, gravure, analyse et transcription sur plusieurs timbres,
  attaques, suivi des notes, accordeur, piano, entrée MIDI, capture ALSA).

## 2.29.0 (2026-12-16) — Mathématiques

Fari calcule juste et s'écrit comme au tableau. Référence complète :
[`MATHS.md`](MATHS.md) ; cinq exemples dans
[`exemples/maths/`](exemples/maths/).

### Nombres exacts

- **Entiers sans limite** : un calcul qui dépasse 64 bits continue en
  grand entier (`2 ** 100`, `30!`, `fibonacci(200)`), toujours de type
  `entier`. Écritures `0xFF`, `0b1010`, `0o17`, `1_000_000`.
- **Fractions** : `fraction(1, 3)`, `½ ⅓ ¼ ¾…`, `2¾` ; exactes entre
  nombres exacts, décimales dès qu'un réel s'en mêle. `/` reste décimal
  (`7 / 2` vaut `3.5`). `exact(0.75)`, `approx(x)`, `numerateur`,
  `denominateur`.
- **Racines et constantes exactes** : `√8` → `2√2`, `∛54` → `3∛2`,
  `sin(π/6)` → `1/2`, `ln(e³)` → `3`. `approx(π, 1000)` donne les
  chiffres exacts (jusqu'à 20 000).
- **Complexes** : `i`, `(1 + 2i)(3 - i)`, `√-4`, `e^(i·π)`, `module`,
  `arg`, `conj`, `polaire`, `forme_polaire`.

### Notation

- Produit implicite (`2x`, `3(x + 1)`, `(a + b)(a - b)`, `2πr`), exposants
  (`x²`, `x⁻¹`, `x^2`), `√ ∛ ∜`, `n!`, `|x|`, `⌊x⌋`, `⌈x⌉`, `30°`,
  `× · ÷ −`, `≤ ≥ ≠`, `∈ ∉`, `∧ ∨ ¬`, `∞`, `Aᵀ`, `A⁻¹`, `sin²(x)`,
  `sin⁻¹(x)`, `∑ ∏ ∫`.
- Une ligne qui finit (ou commence) par `×`, `·`, `÷`, `≤`, `∈`… continue
  sur la suivante, comme avec `+`.

### Calcul formel

- `symboles x, y` (instruction ou fonction) : des inconnues. Les calculs
  qui les contiennent donnent des expressions simplifiées, que l'on
  appelle comme des fonctions (`f(3)`, `f(x + 1)`).
- `developper`, `factoriser`, `simplifier`, `reduire_au_meme_denominateur`,
  `elements_simples`, `substituer`, `evaluer`, `coefficients`, `degre`,
  `division_euclidienne`, `racines`, `interpolation`, `latex`.
- `deriver`, `integrer` (primitive), `integrale` (exacte si possible,
  bornes infinies comprises), `limite` (à gauche, à droite, en ±∞),
  `taylor`, `somme` et `produit` indexés (forme close, séries),
  `tangente_courbe`. Une fonction Fari s'y prête quand elle n'utilise que
  des opérations mathématiques.
- **Équations** : avec une inconnue, `==` construit une équation ;
  `resoudre` (polynômes exacts jusqu'au degré 2, `a·xⁿ + b`, factorisables,
  exponentielles, logarithmes, racines ; numérique sinon ; option
  `{"complexes": vrai}` ; systèmes linéaires et non linéaires).
- **Inéquations** : avec une inconnue, `<`, `≤`, `>`, `≥` construisent une
  inéquation ; `resoudre` rend l'ensemble des solutions
  (`]-∞ ; 2] ∪ [3 ; +∞[`, `ℝ ∖ {0}`), domaine de définition compris.
  Nouveau type `intervalle` : `intervalle(a, b, "[[")` (crochets en texte,
  ou une borne ∞, π, ½…), `intervalle_reel(a, b)`, `∈`, `union`,
  `intersection`, `complementaire`. `intervalle(n)` et `intervalle(a, b)`
  restent la plage d'entiers. Une inéquation à inconnues dans un
  `si` est une erreur explicite.

### Matrices

- Type `matrice` / `vecteur` à coefficients exacts (ou symboliques) :
  `matrice([[1, 2], [3, 4]])`, `matrice(l, c, f)`, `vecteur`, `identite`,
  `diagonale`… ; `+ - * · / **`, `A⁻¹`, `Aᵀ`, `u × v` ; `det`, `rang`,
  `trace`, `inverse`, `noyau`, `image`, `echelonnee`, `valeurs_propres`,
  `vecteurs_propres`, `diagonaliser`, `polynome_caracteristique`,
  `resoudre(A, b)`, `lu`, `qr`, `cholesky`, `svd`, `exp_matrice`.
- Indices à partir de 1 (`M[i, j]`, `M[i]`, `M[-1]`), modification en
  place, parcours des lignes, `longueur`, affichage sur plusieurs lignes.

### Arithmétique, analyse, probabilités

- Primalité (Miller-Rabin, sûre jusqu'à 3·10²⁴), `facteurs_premiers`, `diviseurs`,
  `bezout`, `inverse_modulaire`, `puissance_modulaire`, `restes_chinois`,
  `phi`, `catalan`, `partitions`, `stirling`, `bell`, `bernoulli`…
- `zero`, `zeros`, `newton`, `dichotomie`, `minimiser`, `maximiser`,
  `edo` (Dormand-Prince à pas adaptatif), `suite`, `spline`, `regression`.
- Lois binomiale, Poisson, géométrique, hypergéométrique (exactes avec une
  probabilité exacte), normale, Student, χ², Fisher, exponentielle,
  uniforme, gamma, bêta ; tirages `alea_*` ; `esperance`, `variance_loi`,
  `quantile`.

### Courbes

- `tracer(f, a, b)` ; ou `figure(options)`, `courbe`,
  `courbe_parametrique`, `courbe_polaire`, `courbe_implicite`, `nuage`,
  `histogramme`, `segment`, `placer_point`, `texte_figure`, puis
  `afficher_figure()` ou `enregistrer_figure("f.png" | "f.svg")`.
- Fenêtre : zoom à la molette autour du curseur, déplacement en glissant,
  `R` vue de départ, `O` repère orthonormé, `S` enregistre la vue en PNG,
  `Échap` ferme ; coordonnées sous le curseur.
- Palette lisible par les daltoniens, légende dès deux séries, graduations
  en π, asymptotes coupées.

### Changé

- `matrice(…)` crée une vraie matrice (indices à partir de 1, avec un
  message clair pour `M[0]`). Les anciennes fonctions sur des listes de
  listes (`determinant`, `inverse_matrice`, `matrice_transposee`,
  `matrice_identite`, `produit_scalaire`, `norme_matrice`…) rendent les
  mêmes réels qu'avant ; `det`, `inverse`, `transposee`… sont exactes.
- `fraction(n, d)` rend une vraie fraction ; `f["num"]`, `f["den"]` et les
  `fraction_*` marchent toujours (avec les anciens dicts aussi).
- `sqrt` / `racine` d'un négatif : un complexe (`2i`) au lieu de NaN.
- Un réel infini s'affiche `∞` / `-∞` ; un réel qui s'arrondit à un entier
  garde son `.0` (`2.9999999999999996` → `3.0`).
- `2x` est un produit (avant : « Nombre invalide ») ; `1_` et `0xFG`
  restent des nombres invalides.
- `|` sert de valeur absolue ; dans `fari --shell`, `f || g` et
  `f | tr …` restent des commandes.
- Inchangé : `7 / 2` vaut `3.5`, `sin(0)` vaut `0.0`, `puissance(2, 10)`
  vaut `1024.0`, `reduire(liste, f, départ)` plie une liste,
  `bisection(a, b)` garde son sens.

### Tests

- `tests/maths.rs` : 16 tests de bout en bout (nombres, notation, calcul
  formel, équations, inéquations, matrices, arithmétique, analyse,
  probabilités, courbes PNG/SVG, compatibilité des anciennes fonctions,
  messages d'erreur).
- Tests unitaires dans `src/maths/` (précision, simplification, affichage,
  résolution, intervalles, lois).
- Chaque exemple annoté de `MATHS.md` a été exécuté et comparé.

## 2.28.4 (2026-12-16) — Fils et cellules sans interblocage

### Corrigé

- **Interblocage entre fils et cellules** : une `modifier()` qui attendait
  un fil touchant la même cellule figeait le programme, comme deux fils
  tenant chacun une cellule dans `modifier()` et voulant celle de l'autre.
  Fari note maintenant qui tient quelle cellule et ce que chaque fil
  attend (`src/attente.rs`). Avant d'attendre, un fil suit cette chaîne :
  si elle revient à lui, il reçoit une erreur au lieu d'attendre pour
  toujours. Selon l'ordre, l'erreur vient de `cellule.lire()` (ou
  `ecrire`, `modifier`) dans le fil, ou de `attendre_fil` ; elle
  s'attrape avec `assaier`, et la cellule reste intacte. Afficher la
  cellule depuis un tel fil donne `Cellule(<en modification>)`. Les
  attentes ordinaires ne changent pas : un fil attend toujours qu'une
  `modifier()` d'un autre fil finisse.
- ActivityPub : le serveur ne se bloque plus sur sa cellule d'arrêt si
  un `modifier()` la tient ; il la relit au tour suivant (200 ms).

### Tests

- `tests/revue.rs` : fil attendu dans `modifier()` (les deux ordres),
  deux cellules croisées sur deux fils, affichage depuis un fil attendu.
  Tous bornés à 10 s, ils échouent au lieu de se figer.

## 2.28.3 (2026-12-16) — Correctifs de revue

Correctifs issus d'une revue en sept points de la 2.28.2, vérifiée contre
le code. Trois points ont donné un correctif ; les autres étaient déjà
traités (listes, dicts et fonctions derrière un `Arc`, `turso` figé avec
`=`, récursion bornée) ou relèvent d'un choix de langage (affectation
implicite par `set`).

### Corrigé

- **Cellules** : toucher une cellule depuis la fonction de sa propre
  `modifier()` figeait le programme (le verrou, tenu pendant l'appel,
  n'est pas réentrant). `lire`, `ecrire` et `modifier` y donnent
  maintenant une erreur qui s'attrape avec `assaier` et désigne la valeur
  reçue en argument ; afficher la cellule (`dist(c)`, `texte(c)`, ou
  dans une liste) y donne `Cellule(<en modification>)`. Reste possible :
  deux fils qui s'attendent l'un l'autre, chacun dans la `modifier()`
  d'une cellule que l'autre touche.
- **`querre`** : une écriture mal formée (`querre a b de "mod"`,
  `querre a, de "mod"`, `querre a b`) était acceptée de travers ; elle
  affiche maintenant la syntaxe attendue. Un nom de module sans
  guillemets doit être d'un seul tenant (`querre lib/m.fari`, pas
  `querre lib / m.fari`).
- **Verrous empoisonnés** : un fil qui panique en tenant le verrou d'une
  liste, d'un dict ou d'une cellule ne fait plus paniquer les autres
  fils qui y touchent ensuite. `verrou()` remplace partout
  `lock().unwrap()`.

### Changé

- `Cargo.lock` est suivi par git : les builds (et la CI) utilisent les
  mêmes versions de dépendances.

### Tests

- `tests/revue.rs` : `lire`, `ecrire` et `modifier` réentrants donnent
  une erreur ; afficher la cellule dans sa `modifier()` ne fige pas (test
  borné à 10 s, qui échoue au lieu de se figer) ; formes mal écrites de
  `querre`.

## 2.28.2 (2026-12-08) — Jeux fluides sans carte graphique

Sur une machine sans vraie carte graphique (Chromebook, machine
virtuelle…), les jeux passaient par llvmpipe, le rendu logiciel du
système : une quinzaine de millisecondes par image même vide sur un petit
processeur, bien plus quand il chauffe et ralentit. Fari peint désormais
lui-même ces images.

### Ajouté

- **Rendu logiciel des fenêtres de jeu** : egui prépare les formes de
  l'image (même code que le rendu par carte graphique), Fari les peint sur
  le processeur et donne les pixels au serveur d'affichage (`softbuffer` :
  mémoire partagée sous X11, `wl_shm` sous Wayland). Clavier et souris
  passent par `egui-winit`, comme dans eframe : mêmes événements. La
  fenêtre est pompée dans la boucle partagée (`fenetres::pomper_avec`).
- **Rastériseur des formes egui** (`jeu/raster.rs`), fidèle à egui-wgpu :
  centre des pixels et règle « haut-gauche » (ni pixel peint deux fois, ni
  trou entre deux triangles), couleurs sRGB prémultipliées, textures
  filtrées comme `Rgba8Unorm` (au plus proche ou bilinéaire ; bords
  étirés, répétés ou en miroir ; filtre de réduction), découpe arrondie
  comme le « scissor ». Une grande image est peinte en bandes parallèles,
  au résultat identique quel que soit le nombre de fils.
- **Choix du rendu** : option `rendu` de `jeu_ouvrir` (`"auto"` par
  défaut, `"logiciel"`, `"carte_graphique"`), variable `FARI_JEU_RENDU`
  qui l'emporte sur le script, fonction `jeu_rendu()`. En automatique,
  Fari cherche une fois la carte graphique (comme eframe, `WGPU_BACKEND`
  respecté) : s'il ne trouve qu'un rendu logiciel (llvmpipe, lavapipe,
  SwiftShader) ou rien, il prend le rendu logiciel ; si la carte graphique
  refuse d'ouvrir la fenêtre, le rendu logiciel prend le relais.
- `FARI_JEU_JOURNAL=1` dit quel rendu est choisi et pourquoi, et détaille
  le temps de chaque image en rendu logiciel (egui, pixels, présentation).

### Changé

- **3D logicielle bien plus rapide** (`trois_d/logiciel.rs`), même image :
  les objets opaques passent d'abord sans éclairage (chaque pixel retient
  le triangle visible : même test de profondeur, même ordre, donc même
  gagnant), puis l'éclairage est calculé une seule fois par pixel ;
  triangles parcourus ligne par ligne ; bandes parallèles ; retour en
  sRGB par une table (`math::srgb_rapide`, identique à `math::srgb`).
  L'éclairage saute les lampes hors de portée et le reflet des objets sans
  brillance (contributions nulles, résultat inchangé).
- Le jeu sans fenêtre (tests, captures) passe par le même rastériseur
  que la fenêtre en rendu logiciel ; son fond est noir opaque, comme la
  fenêtre.
- Dépendances ajoutées : `egui-winit` 0.35 (déjà utilisée par eframe),
  `softbuffer` 0.4 (bibliothèques X11/Wayland du système chargées au
  besoin, comme le fait déjà winit : `ldd` ne montre toujours que la
  bibliothèque C du système — libc, libm, libgcc_s).

### Mesures (Chromebook, Celeron N4500 2 cœurs, llvmpipe)

| | carte graphique (llvmpipe) | rendu logiciel |
|---|---|---|
| Image presque vide 640 × 384 | 12 à 18 ms | ~1 ms |
| `sauteur.fari` (640 × 384) | 12,7 ms par image, 35 à 56 i/s, ~1,3 cœur | 4,3 ms par image, 60 i/s, ~0,4 cœur |
| `manege3d.fari` (800 × 500) | 69 ms par image, 12 i/s | 67 ms par image, 14 i/s, moins de processeur |

La 3D logicielle seule est passée de 160 à 53 ms par image sur le manège.

### Tests

- Rastériseur : couverture exacte d'un rectangle, côté partagé sans double
  ni trou (transparence), mélange prémultiplié, découpe arrondie, points
  par pixel, dégradé des sommets, textures au plus proche, répétées,
  bilinéaires, un texel par pixel, mise à jour partielle, libération
  différée, triangles dégénérés, bandes parallèles identiques.
- 3D : bandes parallèles identiques (1 à 4 fils), `srgb_rapide`
  identique à `srgb` sur un million de valeurs.
- `rendu` et `jeu_rendu()` : valeurs, erreurs claires (option et
  `FARI_JEU_RENDU`).

## 2.28.1 (2026-12-07) — Son tout en Rust

### Changé

- Le son des jeux ne passe plus par des bibliothèques C chargées au
  lancement (`libpulse-simple`, `libasound`) :
  - **PulseAudio / PipeWire** : Fari parle lui-même le protocole natif de
    PulseAudio (crate `pulseaudio`, en Rust), que PipeWire comprend aussi.
    Même flux qu'avant : f32 stéréo 48 kHz, ~40 ms d'avance, le serveur
    donne la cadence. Le flux s'annonce « Fari : jeu » avec le rôle
    `game`. `PULSE_SERVER` (`unix:`, `tcp:`), `PULSE_RUNTIME_PATH`,
    `XDG_RUNTIME_DIR` et le cookie (`PULSE_COOKIE`,
    `~/.config/pulse/cookie`) sont lus comme le fait libpulse.
  - **ALSA** : en secours, Fari écrit directement dans la carte son par
    les ioctl du noyau (`/dev/snd/pcmC*D*p`), première carte libre. Le
    format (f32, s32, s24, s16), le nombre de canaux et la fréquence
    s'adaptent à la carte, avec conversion et rééchantillonnage au vol ;
    ~50 ms de tampon en périodes de 10 ms ; reprise après
    sous-alimentation ou mise en veille.
  - `son_sortie()` détaille la carte ALSA utilisée (« ALSA hw:0,0
    (VirtIO PCM 0, 48000 Hz, 2 canaux, s32) »).
- Dépendance `libloading` retirée ; `pulseaudio` 0.3 ajoutée.

### Tests

- Sortie PulseAudio contre un faux serveur (authentification, création du
  flux, demandes d'octets, messages ignorés), lecture des adresses du
  serveur, tailles des structures et numéros d'ioctl ALSA du noyau,
  conversions d'échantillons.
- Vérifié sur Chromebook (PipeWire 1.4) : la note jouée par Fari,
  enregistrée sur la sortie de PipeWire, est identique à celle envoyée
  (durée, fréquence, niveau) ; en ALSA directe, la carte VirtIO tourne en
  s32 48 kHz stéréo pendant toute la note.

## 2.28.0 (2026-12-06) — Jeux vidéo

Fari écrit des jeux : 2D, 3D, son, clavier, souris et manettes, sans
dépendance à installer. Référence complète : [`JEUX.md`](JEUX.md) ; huit
exemples dans [`exemples/jeux/`](exemples/jeux/).

### Cinq façons d'écrire un jeu, un seul moteur

- **Boucle** : `jeu_ouvrir(titre, l, h)` puis `in quant jeu_image(): …`.
  `jeu_image()` affiche l'image, attend la suivante (60 i/s par défaut),
  lit les entrées et rend `faux` à la fermeture ou après `jeu_quitter()`.
- **Rappels** : `jeu_lancer(titre, l, h, {"charger", "mettre_a_jour",
  "dessiner", "touche", "touche_relachee", "clic", "fin"})` ; un rappel
  mal nommé est refusé.
- **Objets et scènes** : archets (ou dicts) avec `mettre_a_jour(dt)`,
  `dessiner()`, `en_collision(autre)`, `touche_appuyee(nom)`, `clic(b)` ;
  scènes avec `entrer`, `sortir`, `dessiner_dessus`, pile de scènes
  (`scene_changer`, `scene_empiler`, `scene_depiler`), scène `transparente`
  pour une pause par-dessus le jeu figé.
- **Déclaratif** : champs `vx`, `vy`, `gravite`, `amorti`, `vmax`,
  `rebond`, `solide`, `traversable`, `duree`, `hud`, `groupe`… ; Fari fait
  la physique (sous-pas, jamais de traversée), écrit `sur_sol`,
  `contre_mur`, `contre_plafond`, et appelle `quand_collision(a, b, f)` ;
  `camera_suivre(objet)`.
- **ECS** : `entite`, `composant_ajouter`, `requete(avec, sans)`,
  `systeme(composants, f, "maj" | "dessin", {sans, par_lot})`,
  `systemes_jouer()`.

### Dessin 2D

- Formes pleines et contours, arcs, secteurs, dégradés, polygones
  quelconques, texte (ancre, retour à la ligne, rotation, polices TTF/OTF
  chargées), en coordonnées logiques : `echelle` `"ajuster"` (bandes),
  `"pixel"` (agrandissement entier), `"etirer"` ou `"aucune"`.
- Couleurs par nom, `#rrggbb(aa)`, listes, `couleur_tsl`,
  `couleur_melanger`, `couleur_transparence` ; une opacité s'écrit en
  fraction (`0.5`) ou de 0 à 255.
- Images (PNG, JPEG, GIF, BMP, WebP, QOI, TGA), planches de sprites,
  animations, cartes de tuiles (seules les cases visibles sont dessinées),
  pixels lus et écrits, images faites par le programme.
- Transformations empilables et caméra 2D (position, zoom, rotation,
  conversions écran ↔ monde).

### Entrées

- Clavier (tenue, appui, relâchement, répétition, position physique pour
  les claviers AZERTY/QWERTY, texte tapé), souris (boutons, molette,
  déplacement, capture).
- Manettes lues dans `/dev/input` sans bibliothèque : boutons nommés par
  position (`"a"`/`"sud"`/`"croix"`…), sticks avec zone morte ronde,
  gâchettes, croix, vibration, branchement à chaud,
  `manette_diagnostic()`, manettes virtuelles (`manette_simuler`).
- `jeu_simuler_touche` et `jeu_simuler_souris` : entrées simulées, prises
  en compte à l'image suivante comme de vraies (les rappels les voient).

### Son

- Décodage en Rust (WAV, MP3, OGG Vorbis, FLAC), mélangeur 48 kHz en
  stéréo (volume, vitesse, panoramique, boucles, fondus, limiteur doux),
  musique lue en continu avec fondu croisé ; sortie par PulseAudio/PipeWire
  ou ALSA chargés au lancement (rien à installer pour compiler ; en
  silence s'ils manquent).
- Synthèse de bruitages (`son_synthe("saut" | "piece" | "explosion"…)`,
  formes d'onde, vibrato, arpèges, filtre), notes et mélodies en notation
  française ou anglaise, accès aux échantillons, enregistrement en WAV.

### 3D

- Cubes, pavés, sphères, cylindres, cônes, tores, plans, panneaux,
  lignes, grilles, modèles OBJ (avec matériaux) ou maillages faits par le
  programme ; textures, transparence, rotation et échelle.
- Caméra en perspective ou orthographique, lumières ambiante,
  directionnelles et ponctuelles (8 au plus), éclairage par pixel,
  brouillard, ciel ; conversions monde ↔ écran et visée du sol à la souris.
- Rendu par la carte graphique (wgpu, anticrénelage 4×) ; rendu logiciel
  identique sans fenêtre.

### Interface et outils

- `ui_bouton`, `ui_case`, `ui_curseur`, `ui_style` : widgets de menus
  pilotables à la souris, au clavier et à la manette.
- Géométrie : collisions entre rectangles, cercles et polygones,
  séparation minimale, lancer de rayon, vecteurs, interpolation, courbes
  d'animation, bruit de Perlin.
- Tests sans écran : `FARI_JEU_SANS_FENETRE`, `FARI_JEU_IMAGES_MAX`,
  `FARI_JEU_CAPTURE`, `FARI_SON=silencieux`, `FARI_SON_ENREGISTRER`.

### Changé

- Les fenêtres `gui_*`, les dialogues et le jeu partagent une seule boucle
  d'événements (`src/fenetres.rs`) : on peut ouvrir un dialogue entre deux
  parties, puis rouvrir un jeu. X11 est préféré à Wayland quand `DISPLAY`
  existe (`FARI_WAYLAND=1` pour l'inverse).
- Dépendances (tout en Rust) : `symphonia` (son), `libloading`, formats
  d'image supplémentaires de `image`.

### Tests

- `tests/jeu.rs` : 18 tests de bout en bout (dessin relu dans les
  captures, styles, son, manettes virtuelles, 3D, interface, exemples
  lancés sans écran) ; tests unitaires du moteur (collisions, physique,
  mélangeur, maillages, matrices) ; section « jeux » de
  `tests/fari/regression.fari`.

## 2.27.3 (2026-12-05) — Effort des agents IA

### Ajouté

- Option `effort` de `ia_demander`, `ia_agent` et `ia_creer_agent` :
  profondeur de réflexion du modèle et dépense de jetons, envoyée comme
  `output_config.effort` de l'API Messages. Valeurs : `bas`, `moyen`,
  `haut`, `tres_haut`, `max` (casse, accents et espaces tolérés : « Très
  haut ») ou leurs noms d'API `low`, `medium`, `high`, `xhigh`, `max`.
  Sans l'option, Claude Opus 5 (modèle par défaut) reçoit explicitement
  `high` ; les autres modèles gardent leur propre défaut.
  Une valeur inconnue est refusée avant tout appel, avec la liste des
  valeurs permises.

```
ia_demander("Résume ce texte : …", {"effort": "bas"})
quet agent <- ia_creer_agent("Tu es un relecteur.", [], {"effort": "tres_haut"})
```

## 2.27.2 (2026-12-05) — Dépendances tout en Rust

Hors bibliothèques du système (libc, X11/Wayland, OpenGL), Fari ne compile
plus aucun code C. Mêmes fonctions, mêmes scripts.

### Changé

- **HTTPS** (`http_get`, `http_post`, `telecharger_json`, agents IA,
  ActivityPub) : `ureq` 3 + `rustls` avec la cryptographie de RustCrypto et
  les certificats racines de Mozilla, au lieu de `ring` (C et assembleur).
  Client commun dans `src/web.rs` (connexions réutilisées, corps de réponse
  limités à 64 Mio). Un statut 4xx/5xx reste une erreur.
- **SQL** (`ouvrir_bd`, `executer_sql`, `requete_sql`, `requete_une_sql`,
  `fermer_bd`, stockage ActivityPub) : moteur Turso, compatible SQLite et
  écrit en Rust, au lieu de SQLite en C (`rusqlite`). Mêmes fichiers `.db`,
  lisibles et modifiables par SQLite dans les deux sens (vérifié). Un fichier
  ouvert par Fari passe en mode WAL ; un `-wal` vide peut rester à côté ;
  `AUTOINCREMENT` ajoute une table interne `__turso_internal_seq_*`. Code
  dans `src/bd.rs` : toutes les ouvertures d'un même fichier dans un
  processus partagent une seule base.
- **Archives zip** : bzip2, xz/lzma et deflate décodés en Rust ; zstd, seul
  format encore en C, n'est plus activé.
- **Fari-Navigator**, `FARI_NAVIGATOR_CHROME=auto` : Fari télécharge et
  décompresse lui-même Chromium (même révision et même dossier de cache
  qu'avant, donc un Chromium déjà téléchargé est réutilisé), au lieu de la
  fonction « fetch » de `headless_chrome`, qui tirait du C (HTTPS, zstd).
  Téléchargement écrit à côté puis renommé : une coupure ne laisse jamais
  une archive tronquée.

### Corrigé

- SQL : un paramètre `octets(…)` est enregistré comme BLOB (il devenait le
  texte « Octets(n) »).
- ActivityPub : l'échec intermittent de
  `follow_accept_et_publication_note_bout_en_bout` (délai dépassé, puis
  401). Le serveur et `ap_acteur_creer` généraient chacun une clé RSA pour
  le même acteur ; le serveur, occupé plusieurs secondes à générer une clé
  destinée à être jetée, ne répondait pas aux pairs venus lire le profil.
  Un verrou par acteur fait attendre le second appelant. Sous charge :
  8 réussites sur 8 au lieu de 6, en deux fois moins de temps.
- ActivityPub : une livraison refusée affiche la raison donnée par le
  serveur distant (signature invalide, clé introuvable…), plus seulement le
  statut HTTP.

### Ajouté

- Tests : `tests/sql.rs` (types, erreurs, fichier relu par un autre
  processus, format SQLite, deux ouvertures du même fichier),
  `tests/zip.rs` (création, formats bzip2/xz/deflate, archive invalide),
  tests de `src/bd.rs`, et une section SQL dans
  `tests/fari/regression.fari`.

## 2.27.1 (2026-12-05) — Terminal graphique sur Chromebook

### Corrigé

- `fari --terminal` sur Chromebook : en Wayland (le mode par défaut de
  winit quand `WAYLAND_DISPLAY` existe), la fenêtre ne recevait jamais le
  focus — ni clavier, ni clics, donc ni saisie ni bouton « + » — et se
  redessinait mal au passage de la souris. La fenêtre passe désormais par
  X11 dès qu'un serveur X est annoncé (`DISPLAY`), où tout marche ;
  `--wayland` (ou `FARI_TERMINAL_WAYLAND=1`) garde Wayland. Dépendance
  directe `winit` 0.30 (même version qu'eframe) pour ce choix.
- `exemples/ecran.fari` : la ligne choisie restait en surbrillance sur la
  première tâche. `dessiner()` lisait `choix` tel qu'il était à la
  définition de la fonction (une fonction garde une copie des variables
  simples) ; elle déclare maintenant `partout choix`. Ce comportement du
  langage est documenté dans Fari.md.

### Ajouté

- `FARI_TERMINAL_JOURNAL=fichier` : journal de diagnostic du terminal
  graphique (événements reçus, focus, échelle, taille, images par
  seconde), qui a servi à trouver le problème Wayland.

## 2.27.0 (2026-12-05) — Shell, écran plein et terminal graphique

Fari devient un terminal Linux, en trois parties.

### Shell Fari (`fari --shell`)

- Shell interactif où commandes Linux et Fari se mêlent : chaque ligne est
  aiguillée (mot-clé Fari, affectation, appel `f(…)` → Fari ; alias,
  commande interne, programme du `PATH`, chemin → commande). Dans un bloc
  Fari tapé sur plusieurs lignes, les lignes de commande sont exécutées
  comme des `$ …`.
- Tuyaux, `&&`, `||`, `;`, `!`, `&`, redirections (`<`, `>`, `>>`, `2>&1`,
  `&>`, `>|`, `<<<`, documents `<<FIN`, `<<-FIN`, `<<'FIN'`), jokers
  (`*`, `?`, `[a-z]`), accolades (`{a,b}`, `{1..10}`, `{01..10..2}`),
  tilde (`~`, `~user`, `~+`, `~-`), variables d'environnement et Fari,
  `${expression Fari}`, `$(commande)`, alias.
- Contrôle des tâches : groupes de processus, Ctrl-Z, `jobs`, `fg`, `bg`,
  `kill %n`, `wait`, avis « Fini » / « Stoppé ».
- Commandes internes : `cd` (`cd -`), `pwd`, `echo`, `export`, `unset`,
  `alias`, `unalias`, `history`, `jobs`, `fg`, `bg`, `kill`, `wait`, `type`,
  `source`/`.`, `true`, `false`, `exit`/`sortir`, `aide`.
- Une fonction Fari s'appelle comme une commande (`salut Adam | tr a-z A-Z`).
- Édition de ligne : historique (`~/.fari_historique`), complétion
  (commandes, chemins, variables, noms Fari), coloration, suggestions tirées
  de l'historique, invite avec dossier, branche git, tâches et dernier
  statut ; invite personnalisable par une fonction Fari `invite()` ;
  fichier de démarrage `~/.farirc`.
- « commande introuvable » avec suggestion (`gti` → « git ») ; la distance
  de suggestion compte une transposition comme une seule faute.
- `fari --shell -c "texte"` et `fari --shell script` (arguments `$1`…).

### Commandes dans le langage

- `$ commande` en début d'instruction (sur plusieurs lignes si elle n'est
  pas finie : guillemet ouvert, `|` final, document) et `$(commande)` dans
  une expression (texte, sans les fins de ligne finales). Une liste Fari
  devient un argument par élément.
- Fonctions `sh`, `sh_sortie`, `sh_lignes`, `sh_statut` (alias `shell_*`).
- Ctrl-C interrompt un script ou une ligne du REPL (« Interrompu
  (Ctrl-C). », code 130) ; `attendre` est interruptible ; `assaier` ne
  l'attrape pas.
- `sortir(code)` accepte un code de sortie.
- Sortie fermée (`fari script | head`) : arrêt silencieux, code 141, sans
  panique.
- REPL et shell : une ligne qui finit par un opérateur, une virgule ou un
  crochet ouvert attend la suite (`parser::wants_more`).
- rustyline garde l'entrée tapée d'avance entre deux lignes (fonction
  `buffer-redux`) : un collage de plusieurs lignes n'en perd plus.

### Écran plein (`tui_*`)

- `tui_ouvrir`, `tui_fermer`, `tui_ouvert`, `tui_taille`, `tui_effacer`,
  `tui_ecrire`, `tui_remplir`, `tui_cadre` (simple, double, arrondi,
  épais, ascii), `tui_barre` (au huitième de case), `tui_rafraichir`
  (seules les cases changées sont envoyées), `tui_curseur`, `tui_touche`,
  `tui_evenement` (touches, souris, redimensionnement, collage),
  `tui_menu`, `tui_saisie`, `tui_contenu`, `tui_largeur_texte`.
- Styles : couleurs par nom, `#rrggbb`, `[r, g, b]` ou 0-255, gras,
  atténué, italique, souligné, inverse, barré. Caractères larges et
  combinants pris en compte. Coordonnées à partir de 1.
- Le terminal est toujours rétabli (fin, erreur, Ctrl-C). Écran virtuel
  (`{"virtuel": vrai}`) pour les tests. Démo : `exemples/ecran.fari`.

### Terminal graphique (`fari --terminal`)

- Fenêtre egui à onglets ; chaque onglet lance le shell Fari (ou `-e
  programme`) dans un pseudo-terminal émulé par `alacritty_terminal`.
- Couleurs 16/256/vraies couleurs, gras, italique, soulignés (simple,
  double, ondulé, pointillé, tirets, en couleur), barré, atténué, inverse ;
  écran alternatif, souris (X10/SGR), collage encadré, titres, liens OSC 8,
  presse-papiers OSC 52 (écriture seule), historique de 10 000 lignes.
- Traits de cadre, blocs, braille et flèches powerline dessinés à la case
  près ; DejaVu Sans Mono (gras, oblique) si elle est installée.
- Sélection (glisser, double clic : mot, triple clic : ligne, Maj+clic :
  étendre), Ctrl+Maj+C/V, clic du milieu, Ctrl+clic sur un lien, menu au
  clic droit, zoom (Ctrl+ +/-/0), Maj+PgPréc/PgSuiv, nouvel onglet dans le
  dossier de l'onglet actif, nouvelle fenêtre, fichiers déposés insérés
  comme chemins, thèmes `sombre` et `clair`, `--police`, `--dossier`.

### Corrigé

- Shell : un texte collé sur plusieurs lignes faisait boucler la
  coloration de la ligne.

## 2.26.1 (2026-11-29) — Numéros de version et mode interactif

- Version affichée : le mode interactif (« Fari 2.7 »), `fari_version()`
  (« 2.0.0 »), `systeme_version()` et `aide()` (« Fari 2.0 ») donnent maintenant
  celle de `Cargo.toml`. Un script qui comparait `fari_version()` à "2.0.0" est
  à adapter.
- Mode interactif : la fin d'un bloc est décidée par le parser
  (`parser::block_left_open`). Un en-tête sans `:` final qui contient un `:`
  (`si d["a:b"]`) attend désormais son `ci fine`.
- Clippy ne signale plus d'erreur : boucle qui ne bouclait jamais dans `assaier`
  (`interpreter.rs`), remplacée sans changer le comportement, et `3.14` dans un
  test du lexer.

## 2.26.0 (2026-11-29) — Instructions lues par jetons

Suite de 2.25.0 : `src/parser.rs` est réécrit. Les instructions et les blocs
sont lus directement sur les jetons, sans recopier ni redécouper les lignes.

- **Corrigé**, auparavant lu de travers :
  - `si a: x` suivi d'`altresi:` dans une fonction (le `ci fine` fermait la
    fonction) ;
  - en-tête sans `:` final contenant un `:` (`si d["a:b"]`, `savir f(x: entier)`)
    dans un bloc, refermé trop tôt ;
  - `si a: si b:` + bloc (le corps s'exécutait toujours) ;
  - `visita https://exemple.com/` (avalait la ligne suivante) ;
  - `si damno: x` sur une ligne (corps ignoré) ; `si damnoiselle` (pris pour un
    gestionnaire d'erreur) ; `querre "pas de ça"` (coupé sur « de »).
- **Désormais accepté** : corps sur une ligne pour `altresi`, `in quant`,
  `por cadhuna`, `de`, `finalement` ; `autrement: x` après un `cas` à bloc ;
  `si(a):` ; `returnar savir(x):` à bloc ; un mot-clé comme variable
  (`selon <- 3`).
- **Désormais une erreur claire**, auparavant accepté sans effet utile :
  `quet x: entier <- 5` (créait une variable « x: entier »), `archet A(B)`,
  `altresi` sans `si`, ligne perdue dans un `selon` (ignorée), texte entre `)`
  et `:` dans `savir f(x) -> type:`.
- **Bornes** : blocs imbriqués limités comme les expressions (80 au total).
- Une commande « bareword » ne se prolonge à la ligne qu'avec `\`.
- **Comparaison avec 2.25.0** : même arbre, lignes comprises, pour tous les
  programmes du dépôt ; plusieurs centaines de milliers de programmes aléatoires
  à blocs imbriqués, sans différence autre que les corrections ci-dessus.
  Lecture environ 2× plus rapide (4× depuis 2.24.4).
- API : `parser::parse(source)` remplace `preprocess_lines` + `Parser::new`.

## 2.25.0 (2026-11-29) — Lexer et nouvelle lecture des expressions

Les expressions ne sont plus lues en cherchant des morceaux de texte mais par
jetons.

- **`src/lexer.rs`** : découpe la source en jetons, sans jamais échouer ni
  paniquer. Le parser de lignes s'en sert aussi pour ignorer le contenu des
  chaînes (`mask_strings`), à la place de suivis de guillemets écrits à la main.
- **`src/expr.rs`** : parser d'expressions (priorités inchangées, y compris `-`
  plus fort que `+` : `"reste : " + n - 1`).
- **Corrigé**, auparavant refusé : `10 / 2 * 5`, `10 % 3 * 2`, `2 * 7 // 2` ;
  `f(")")`, `f("(")`, `d["]"]` ; `f("dit \"a, b\"")` ; `x1e-5` ;
  `nouveau A().m()` ; `o.m(1)(2)` ; `x+<-1` ; `l[1.. pas 2]`.
- **Corrigé**, auparavant lu de travers sans erreur : `x +<- nouveau A()`
  (créait une variable « x + ») ; `x <- nouveau A() + 1` (perdait `+ 1`) ;
  `savir(x): distance * x` (ne renvoyait rien, à cause de « dist »).
- **Désormais une erreur claire**, auparavant accepté par accident :
  guillemet non échappé (`'l'eau'`), `{1, 2}` (donnait `{}`), `"{"` (écrire
  `"{{"`), JSON sans accolades doublées (`'{"cle": "v"}'`, texte tronqué),
  `2.5 == 1 == x`.
- **Bornes** : profondeur (80) et hauteur d'arbre (250) bornées, y compris les
  compréhensions, lambdas, paramètres par défaut et `si a: si b: …` sur une
  ligne. Le test d'imbrication de 2.24.4 débordait la pile de 2 Mo en debug ;
  il passe.
- **Comparaison avec l'ancien parser** : tous les programmes du dépôt donnent le
  même arbre, sauf un test ActivityPub qui envoyait un JSON tronqué (corrigé :
  accolades doublées). 552 515 expressions aléatoires identiques ; les 19
  différentes sont des erreurs de l'ancien. Lecture environ 2× plus rapide.

## 2.24.4 (2026-07-27) — Fix : stack overflow sur expressions profondément imbriquées (fuzzing 1h)

Suite du run de fuzzing (`cargo-fuzz`, cible `parser`) laissé tourner ~1h.
Deux crashs distincts, même cause racine : `parse_primary`/`parse_unary`
et `parse_or`/`parse_and`/`parse_add`/`parse_sub` n'ont aucune limite de
profondeur.

- **`src/parser.rs`** : nouveau champ `Parser::expr_depth` (`Cell<u32>`,
  remis à 0 à chaque nouvelle instance de `Parser`, sous-parsers de bloc
  inclus) + garde RAII `enter_expr_depth`/`ExprDepthGuard`, posée dans
  `parse_primary`/`parse_unary` (auto-appels récursifs directs, hors du
  chemin `parse_expr` normal, donc jusque-là sans aucune borne). `MAX_EXPR_DEPTH
  = 200`, marge large pour tout script légitime.
  1. Chaîne d'attributs très longue (`a.b.c...`, ~2000 points chaînés) :
     récursion de parsing elle-même débordait la pile (ASAN stack
     overflow).
  2. Chaîne de moins unaires (`-----...5`, ~1000 niveaux) : le parsing ne
     récursait pas (dépliée en boucle par `parse_sub`), mais l'`Expr`
     résultant chaîné sur ~1000 niveaux faisait déborder la pile à la
     désallocation (`Drop` récursif dérivé). Fix symétrique côté
     construction : `check_chain_len` dans `parse_or`/`parse_and`/
     `parse_add`/`parse_sub`, appliqué à la longueur de la chaîne
     d'opérandes de même précédence avant de la replier en arbre `BinOp`.
  Les deux cas renvoient désormais une `FariError` claire (« Expression
  trop profondément imbriquée ») au lieu de planter le processus.
- Tests : 2 nouveaux tests unitaires (`expression_profondement_imbriquee_
  erreur_propre_pas_de_panique`, `expression_moderement_imbriquee_
  toujours_ok` — vérifie l'absence de faux positif jusqu'à 50 niveaux
  d'imbrication/chaînage/parenthésage). **235 tests Rust verts.**
- Les 5 artefacts de crash accumulés dans `fuzz/artifacts/parser/`
  (dont les 2 ci-dessus et 3 autres déjà couverts par les correctifs
  `find_keyword_in`/`nouveau Classe(...)` des commits précédents)
  re-vérifiés un par un contre le binaire instrumenté actuel : aucun ne
  reproduit plus.

## 2.24.3 (2026-07-21) — Maintenance : mise en place du fuzzing (cargo-fuzz), premier bug trouvé

Dernière étape de la ronde de maintenance (clippy → cargo audit → fuzzing).
Objectif : détecter systématiquement le pattern de bug dominant de cette
session (bornes de slice non vérifiées l'une par rapport à l'autre avant
un slicing) au lieu de compter sur la relecture manuelle.

- **`src/lib.rs`** (nouveau) : le crate n'exposait qu'un binaire
  (`src/main.rs`), donc aucun module interne n'était atteignable depuis
  l'extérieur — nécessaire pour que `cargo-fuzz` puisse appeler le parser.
  Réexporte tous les modules (`ast`, `error`, `parser`, `value`,
  `interpreter`, `builtins`, `activitypub`, `gui`, `ia`) + `run_source`
  (déplacé depuis `main.rs`) + nouvelle fonction `parse_only(source)`
  (lexage + parsing sans exécution, la cible du fuzzing). `Cargo.toml`
  gagne une section `[lib]` ; `main.rs` importe désormais `fari::…` au
  lieu de redéclarer ses propres `mod`. Comportement du binaire inchangé
  (vérifié : `--version`, exemples, suite de tests complète).
- **`fuzz/`** (nouveau, `cargo fuzz init` + `cargo fuzz add parser`) :
  cible `fuzz/fuzz_targets/parser.rs` qui appelle `fari::parse_only` sur
  une entrée arbitraire — une erreur de syntaxe est un `Err` normal,
  toute panique est un vrai bug.
  - Nécessite la toolchain **nightly** (installée localement,
    `rustup toolchain install nightly`) : `cargo-fuzz`/libFuzzer
    utilisent des drapeaux `-Z` (instrumentation ASAN + couverture)
    réservés au compilateur nightly.
  - **Contrainte mémoire de cette machine** (6,4 Go de RAM, pas de swap) :
    la compilation instrumentée de la chaîne complète de dépendances
    (`eframe`/`wgpu`/`headless_chrome`, aucun cache réutilisable avec le
    profil ASAN) a fait sauter le OOM killer (`SIGKILL`, code 9) en
    parallélisme par défaut. Corrigé en forçant un seul job de
    compilation (`CARGO_BUILD_JOBS=1`) — plus lent (~15 min) mais stable.
- **Premier bug trouvé dès la première minute de fuzzing** —
  confirme la valeur de l'outil : `nouveau Classe(args)` (instanciation)
  cherchait le premier `(` (`find`) et le dernier `)` (`rfind`) sans
  jamais vérifier `lparen < rparen`. Une entrée comme `nouveau )(` a un
  `)` **avant** le `(` — `rest[lparen+1..rparen]` panique alors avec
  « byte range starts at 2 but ends at 0 » au lieu de renvoyer une
  `FariError`. Même famille exacte que les bugs de bornes trouvés
  manuellement en 2.23.3, mais détecté ici automatiquement. Corrigé avec
  une vérification `rparen < lparen` avant le slicing. Test de régression
  ajouté dans `src/parser.rs`.
- Fuzzing volontairement de courte durée pour cette ronde (validation de
  l'outillage + premier passage) — à relancer plus longtemps
  ponctuellement, pas en continu (pas de CI dédiée pour l'instant, coût
  mémoire trop élevé sur cette machine pour l'automatiser sans réglage
  supplémentaire).

229 tests Rust verts (228 + le nouveau test de régression).

## 2.24.2 (2026-07-20) — Maintenance : reste des lints clippy triés

Suite du nettoyage clippy (2.24.1), reste des ~94 avertissements après le
retrait des 550 `return` inutiles.

- **`cargo clippy --fix` (passe générale, sans lint restreint)** : corrige
  automatiquement `args.get(0)` → `.first()` (40), `strip_prefix`/
  `strip_suffix` manuels là où l'auto-fix s'applique, `split_once` manuel
  (5), `repeat().take()` (6), `map_or` simplifiable (3), et une poignée
  d'autres lints ponctuels (`or_insert_with`, `format!` inutile, `if`
  repliable, durée de vie élidable, `is_multiple_of` manuel, `?`
  superflu). ~60 avertissements résolus sans risque sémantique.
- **`src/builtins/mod.rs` — garde tautologique retirée** : l'arme de match
  `"entier" | "int" | "en_nombre" if name != "en_nombre" || true =>` avait
  une garde toujours vraie (`X || true`), donc sans aucun effet — vestige
  de refactor, signalé par `overly_complex_bool_expr`. Retirée (comportement
  strictement identique, vérifié manuellement : `en_nombre` reste un alias
  de conversion entière).
- **Deux fixes triviaux dans `parser.rs`** : commentaire de fichier `///`
  suivi d'une ligne vide (documentait accidentellement le `use` suivant,
  `empty_line_after_doc_comments`) changé en `//` ; un `.clone()` sur un
  singleton remplacé par `std::slice::from_ref` (`cloned_ref_to_slice_refs`).
- **~31 avertissements restants, examinés et volontairement non corrigés**
  (style pur, sans bénéfice de sûreté, risque de régression disproportionné
  vu qu'ils touchent `parser.rs`/`algo.rs`) :
  - `manual_strip` (16, surtout `parser.rs`) : préfixes/suffixes toujours
    ASCII (mots-clés, `':'`), donc déjà sûrs — pas de risque de panique de
    frontière UTF-8 à corriger, contrairement à ce qu'on aurait pu craindre.
  - `needless_range_loop` (9, `algo.rs` : `inverse_matrice`/déterminant) :
    indexation 2D dans une table de programmation dynamique — le lint est
    connu pour donner de mauvaises suggestions sur ce genre de code, pas
    de gain réel à restructurer en itérateurs.
  - `too_many_arguments` (`activitypub/storage.rs::add_inbox_item`, 8/7) :
    regrouper les arguments dans une struct serait un vrai changement de
    signature (et de tous les appelants) pour un gain cosmétique.
  - `enum_variant_names`, méthode `to_*` qui devrait prendre `&self`,
    type complexe à factoriser, paramètre `line` utilisé seulement dans la
    récursion (`determinant`, threadé pour cohérence de signature avec les
    autres builtins, jamais utilisé pour une erreur dans cette fonction —
    pas un bug).

228 tests Rust toujours verts.

## 2.24.1 (2026-07-19) — Maintenance : nettoyage clippy + correctif de sécurité quick-xml

Suite de la préparation v1.0, en mode maintenance (le langage reste la
priorité, pas de nouvelle fonctionnalité) : dette clippy et audit des
dépendances (`cargo audit`, jusqu'ici jamais exécuté sur ce projet).

- **Nettoyage clippy — `needless_return`** : 550 `return` explicites en fin
  de bras de `match`/de fonction retirés, tous dans `src/builtins/mod.rs`
  (le gros dispatcher de builtins). Fix mécanique via
  `cargo clippy --fix`, aucune sémantique changée (vérifié par diff +
  suite de tests complète). 644 avertissements clippy au départ ; 550
  résolus par cette seule passe.
- **`cargo audit`** (nouvel outil, jamais utilisé sur ce projet) : scan de
  598 dépendances, 5 vulnérabilités connues trouvées :
  - **`quick-xml` 0.36.2 → corrigé (bump vers 0.41)** : deux failles
    sévérité haute (7.5) — temps quadratique sur la vérification
    d'attributs dupliqués, et allocation non bornée sur les déclarations
    d'espace de noms (DoS mémoire). Directement exploitable : `lire_xml`/
    `xml_analyser` sont des builtins Fari exposés au script, donc à du XML
    potentiellement non fiable (fichier lu, réponse HTTP...). Seule l'API
    `Reader`/`Event` (lecture) est utilisée dans `io.rs`, stable entre les
    deux versions — bump sans changement de code, vérifié manuellement
    (`lire_xml` sur un XML avec attributs et enfants multiples) en plus de
    la suite de tests (aucun test automatisé n'existait pour les fonctions
    XML avant ce correctif).
  - **`rsa` 0.9.10 — non corrigé, aucun fix disponible en amont**
    (RUSTSEC-2023-0071, « Marvin Attack », canal auxiliaire temporel sur la
    récupération de clé, sévérité moyenne 5.9). Utilisé par le module
    ActivityPub pour les HTTP Signatures RSA-SHA256 — surface réseau
    réelle. Un `rsa 0.10.0-rc` existe sur crates.io mais reste une
    pré-version ; ne pas y basculer sans confirmation qu'elle corrige
    réellement l'avis et sans plus de recul sur sa stabilité. **Risque
    accepté et documenté**, à réévaluer si un correctif stable sort.
  - **`ttf-parser` 0.25.1 — non actionnable directement** : simple avis
    « non maintenu » (pas une vulnérabilité), dépendance transitive de la
    pile `eframe`/`winit` (rendu de police pour la décoration de fenêtre
    Wayland via `sctk-adwaita`) — dépend d'une mise à jour en amont.
  - Une seconde alerte `quick-xml` (0.39.4) subsiste mais vient de
    `wayland-scanner` (dépendance de **build** de la pile Wayland
    d'`eframe`/`winit`, génère du code à la compilation à partir de
    fichiers protocole XML fournis par le projet, aucune entrée
    utilisateur) — hors de notre contrôle direct, pas de surface
    d'attaque réelle.

228 tests Rust toujours verts.

## 2.24.0 (2026-07-19) — Préparation v1.0 : licence, README, CI, CLI, exemples débutants

Sur question d'Adam (« considère la v1.0, qu'est-ce qu'il manquerait ? »),
audit livré puis implémenté intégralement : ce que le langage lui-même
attendait était déjà en ordre (voir entrées ci-dessous), ce qui manquait
relevait entièrement de ce qui entoure le code.

- **`LICENSE`** : GPLv3 (choix d'Adam parmi MIT/Apache 2.0/GPLv3 proposés —
  « le plus complet/complexe »). Mentionné dans `Cargo.toml` (`license`,
  `repository`).
- **`README.md`** (nouveau) : porte d'entrée pour un nouvel arrivant —
  présentation, installation, exemple minimal (testé), liens vers
  `Fari.md`/`NAVIGATOR.md`/`exemples/`. Absent jusqu'ici.
- **`--version`/`-V` et `--help`/`-h`** ajoutés au binaire (`src/main.rs`).
  Absents jusqu'ici.
- **`.github/workflows/ci.yml`** (nouveau) : build + `cargo test` sur
  push/PR vers `master`. Aucun test de la suite n'exige Chromium ni de
  clé API Anthropic réelle, donc la CI tourne sans secret ni service
  externe. Dépendances système X11/gtk installées via apt pour
  `eframe`/`egui`.
- **`exemples/bonjour.fari`** + **`exemples/premiers_pas.fari`** (nouveaux) :
  les 3 exemples existants (blockchain/tris/héritage) étaient tous avancés,
  sans point d'entrée pour un débutant absolu.
- **`CHANGELOG.md`** (ce fichier, nouveau) : tout l'historique daté qui
  vivait dans `Fari.md` (823 lignes) en a été extrait, du plus récent au
  plus ancien, avec la correspondance version↔date vérifiée via
  `git log`. `Fari.md` redevient une pure référence (contexte, build,
  architecture, syntaxe) — ~200 lignes, plus gérable comme point d'entrée
  de session.

228 tests Rust toujours verts (aucun changement de code interpréteur,
seul le CLI a un vrai changement de code).

## 2.23.3 (2026-07-19) — Chasse aux bugs : cœur du langage, builtins restants, Fari-Navigator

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

Tests : 16 nouveaux tests unitaires sur la logique pure des corrections de
panics/parsing (aucun test unitaire ajouté pour `navigator.rs` — pas
testable sans navigateur réel, cohérent avec le reste du fichier ; les
trois bugs restent vérifiés soit en conditions réelles soit par lecture
attentive croisée avec l'agent). **228 tests Rust verts.**

⚠️ Leçon confirmée une troisième fois : le pattern « bornes non vérifiées
l'une par rapport à l'autre avant un slicing » et « état partagé qui reste
incohérent après une erreur mi-chemin » sont les deux angles morts les plus
productifs de ce projet — aucun des 9 bugs n'était détecté par les 212
tests précédents.

## 2.23.2 (2026-07-19) — Chasse aux bugs élargie au reste du projet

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

Tests : 3 nouveaux tests unitaires (`est_auto_reference`, y compris
insensibilité à la casse du domaine). **212 tests Rust verts.**

## 2.23.1 (2026-07-18) — Historique d'agent persistant corrompu par un échec d'outil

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

Tests : 4 nouveaux tests unitaires sur `executer_tour_outils` (outil
inconnu, succès, blocs non-`tool_use` ignorés, plusieurs blocs dont un en
échec — vérifie que *tous* reçoivent un `tool_result`). **209 tests Rust
verts.**

## 2.23.0 (2026-07-18) — `gui_fenetre` : layout imbriqué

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

Tests : 5 nouveaux tests unitaires (parsing récursif, valeurs par défaut,
traversée des conteneurs). **205 tests Rust verts.**

## 2.22.0 (2026-07-18) — Agents IA, tier 3 : multi-agents persistants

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

Tests : 5 nouveaux tests unitaires dans `src/ia.rs` (création, poignée
inconnue sur `ia_envoyer`/`ia_historique`, introspection, fermeture — état
pur, sans réseau). **200 tests Rust verts.**

## 2.21.0 (2026-07-18) — Agents IA, appel de Claude + boucle d'outils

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
  classique (`ureq`), comme le reste du client HTTP de Fari.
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

Tests : 8 nouveaux tests unitaires dans `src/ia.rs`. **195 tests Rust
verts.**

## 2.20.0 (2026-07-17) — GUI : fenêtre interactive avec callbacks (tier 2)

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
  en parallèle voit ses changements reflétés dans la fenêtre
  (`request_repaint_after` ~10Hz) et vice-versa. Les callbacks capturent
  `etat` par closure lexicale normale, pas besoin de le passer en argument.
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

Tests : 11 tests unitaires dans `src/gui.rs` (`parse_widget_specs`,
`default_for`, `seed_defaults` — logique pure, séparée du rendu egui).
**187 tests Rust verts.**

## 2.19.0 (2026-07-16, vérifié visuellement le 2026-07-17) — GUI : boîtes de dialogue

Nouveau `src/gui.rs` (`egui`/`eframe` 0.35, X11/Wayland via `winit`). Scope
volontairement limité au **tier sûr** discuté avec Adam (boîtes de dialogue
bloquantes) — le tier « fenêtre interactive avec callbacks Fari » n'a pas été
attaqué à ce stade : il exigerait que la boucle d'événements native rappelle
l'interpréteur en cours d'exécution, un vrai changement d'architecture au
risque et effort nettement supérieurs (traité séparément en 2.20.0).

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
  depuis Fari !")` relancé une fois qu'Adam a eu une fenêtre Linux/Crostini
  fonctionnelle sur son Chromebook (après redémarrage — le blocage précédent
  était un bug ChromeOS/Crostini, erreur 74 `START_LXD_FAILED_SIGNAL`, pas un
  problème de code ou de rendu). Fenêtre affichée correctement (titre, texte,
  bouton OK), fermeture normale.

Tests : 6 tests unitaires dans `src/gui.rs` (`parse_field_specs`,
`build_result_dict` — la logique qui peut réellement contenir des bugs,
séparée du rendu egui lui-même). **176 tests Rust verts.**

Crates ajoutées : `eframe` (feature `x11`), `egui` 0.35.

## 2.18.0 (2026-07-15) — ActivityPub : serveur fédéré pur Rust

Nouveau module `src/activitypub/` (5 fichiers : `actor`, `crypto`, `delivery`,
`server`, `storage`, orchestrés par `mod.rs`). **Un acteur par appel** de
`ap_serveur_ecouter` — pas de multi-tenant, cohérent avec l'esprit « langage
de script » plutôt que plateforme d'hébergement. Aucun état côté
`Interpreter` : chaque verbe reçoit `(nom, domaine, chemin_bd)` et rouvre sa
propre connexion SQLite (SQLite gère nativement l'accès concurrent
multi-connexions, ce qui rend ce choix sûr entre threads).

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
- Crates ajoutées : `rsa` (features `sha2`, `pem`), `tiny_http`.
- Tests : `tests/activitypub.rs` (3 — aller-retour follow/accept/publish/receive
  entre deux acteurs locaux avec vraie crypto ; WebFinger + profil + résolution ;
  rejet d'une requête non signée, vérifié 401). Stabilité vérifiée sur plusieurs
  exécutions répétées. **170 tests Rust verts.**
- Portée assumée : un seul acteur par processus (pas de fédération
  multi-tenant), politique d'auto-acceptation des Follow fixe (pas de
  modération), Like/Announce/Delete/Update stockés génériquement dans la
  boîte de réception sans traitement sémantique dédié. Interopérabilité avec
  de vraies instances Mastodon non testée en direct (nécessiterait un accès
  réseau externe) — la vérification la plus forte possible dans cet
  environnement est le pipeline complet Fari-à-Fari (vraie crypto, vrai
  HTTP, vrais documents JSON-LD).

## 2.17.0 (2026-07-14) — Sockets bruts : TCP + UDP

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
  timeout_ms])` → dict `{id, hote, port}` du client accepté ; `fermer_ecoute_tcp(id)`.
- **UDP** : `socket_udp([hote="0.0.0.0", port=0])` → id (lié/bind ; port 0 =
  éphémère, façon client) ; `envoyer_udp(id, hote, port, données)` ;
  `recevoir_udp(id[, max[, timeout_ms]])` → dict `{donnees, hote, port}` ;
  `fermer_udp(id)`.
- Timeout expiré → message clair « délai dépassé » (pas l'errno OS brut).
  Erreurs réseau (connexion refusée, poignée invalide…) → `FariError::at`
  avec contexte (hôte:port, nom du verbe).

Tests : `tests/net.rs` (7 — aller-retour TCP/UDP via `fil` + `cellule` de
synchronisation dans le même script, pas de service externe). **167 tests
Rust verts.**

## 2.16.0 (2026-07-13) — Affectation de tranche sur texte

`s[a..b] <- v` marche désormais aussi sur le **texte**, pas seulement les
listes (2.13). Le texte étant immuable (`String` simple, pas de conteneur
partagé), l'implémentation ne mute pas en place : elle reconstruit la chaîne
entière (splice de caractères pour un pas 1, remplacement 1-à-1 taille
imposée pour un pas ≠ 1 — mêmes bornes base-1/négatives que la lecture) puis
**réaffecte** la nouvelle chaîne via le même chemin que `s <- val` /
`l[i] <- val` / `obj.attr <- val` (nouvelle fonction `expr_to_assign_target`
qui convertit l'`Expr` cible de la tranche en `AssignTarget` classique). Ce
détour recursif gère gratuitement les cibles imbriquées : `noms[i][a..b]`,
`obj.champ[a..b]`. Cible non réassignable (ex. `f()[a..b] <- v`, résultat
d'appel) → erreur claire plutôt qu'un échec silencieux.

Tests : 3 cas dans `tests/lvalues.rs` (→ 24) + section dédiée dans
`tests/fari/regression.fari` (6 assertions).

## 2.15.0 (2026-07-13) — Types optionnels + meilleurs messages d'erreur

Paramètres de fonction/méthode/lambda acceptent une **annotation de type
optionnelle**, vérifiée à l'appel (pas au parsing — permet les classes
définies plus loin dans le fichier) : `savir carre(x: entier): x * x`. Types
acceptés : les noms de `Value::type_name()` (`entier`, `reel`, `texte`,
`bool`, `liste`, `dict`, `ensemble`, `file`, `pile`, `octets`, `cellule`,
`fil`), `nombre` (alias entier **ou** réel), `quelconque`/`any` (tout type),
ou un nom d'archet (une sous-classe est acceptée pour une annotation parente).
Sans annotation : comportement inchangé (rétrocompatibilité totale). L'AST
`ast::Param { name, type_ann, default }` remplace le tuple
`(String, Option<Expr>)` partout (FuncDef/MethodDef/Lambda).

Corrigé au passage un vrai bug systémique : `Expr::Call`/`CallExpr`/
`MethodCall`/`New` ne portaient **aucun numéro de ligne** dans l'AST —
`call_function` recevait toujours `line=0`, donc toute erreur runtime déclenchée
*dans un appel* (paramètre manquant, erreur d'un builtin…) affichait
« Ligne 0 » au lieu de la vraie ligne. Les 4 variantes portent maintenant un
champ `line` réel, threadé jusqu'aux builtins (algo/math/system/navigator).

Autres améliorations de messages :
- Arité stricte pour les fonctions (`savir`, pas les méthodes — rétrocompat) :
  trop d'arguments **et** paramètre manquant sont désormais des erreurs
  explicites citant le nom de fonction, le paramètre, attendu/reçu.
- Suggestions « Vouliez-vous dire « x » ? » (distance de Levenshtein,
  `error::suggest`) sur variable inconnue, attribut inconnu, méthode/attribut
  inconnu sur une instance, archet inconnu à l'instanciation.

Tests : `tests/error_messages.rs` (11 — lignes correctes, suggestions,
arité, types).

## 2.14.0 (2026-07-12/13) — Concurrence (vrais threads) + modules/espaces de noms

- **Concurrence — vrais threads.** Modèle **mémoire partagée** : `Value` est
  `Send + Sync` (`Arc`/`Mutex`). Verbes : `partage(v)` → **cellule** partagée
  thread-safe (méthodes `.lire()`, `.ecrire(v)`, `.modifier(fonction)`
  lecture-modification-écriture atomique) ; `fil(fonction[, args…])` → lance
  un **vrai thread OS** (interpréteur neuf ensemencé avec l'environnement
  courant ; listes/dicts/cellules restent partagés — même `Arc`) ;
  `attendre_fil(f)` / `attendre_fils([f…])`. Vérifié en live : 4 fils × 1000
  `modifier` = **4000 exact** (atomicité, pas de perte) ; accélération réelle
  **1,82×** (calcul lourd 4 fils).
  - **Perf interpréteur** : ~**2,0×** au total (bench 1M : 608→304 ms) via
    FxHash pour les portées + `set` sans réallocation + réutilisation de la
    table de portée dans les boucles (`clear_top` au lieu de push/pop qui
    allouait une HashMap par tour) — dépasse même la version pré-`Arc/Mutex`
    (346 ms). Slots de variables statiques écartés (trop risqués vu les
    closures par nom / REPL / `global` / instantanés d'env pour threads &
    modules).
- **Modules / espaces de noms** — `querre "m" comme M` (namespace `M.f`/`M.x`,
  module = instance « module », récursion mutuelle via injection du
  namespace à l'appel) ; `querre a, b de "m"` (sélectif). Classes d'un
  module restent globales (limite documentée). `tests/modules.rs` (5).
- Retour implicite des fonctions nommées inline (`savir nom(x): expr`)
  harmonisé avec les lambdas.

## 2.13 et antérieur

Voir l'historique git (`git log --oneline`) pour le détail des versions
2.0 à 2.14 — précédence puissance/unaire, affectation de tranche sur
listes, échappement `{{ }}`, etc. Les entrées ci-dessus couvrent le
développement à partir de la réécriture Rust stabilisée.

---

## Fari-Navigator

Historique de développement de Fari-Navigator (pilotage de navigateur réel
via CDP). Statut : **complet**, ne reçoit plus que des corrections de bugs
(voir les entrées 2.23.2/2.23.3 ci-dessus pour les derniers correctifs).
Référence (architecture, syntaxe, verbes) : [`NAVIGATOR.md`](NAVIGATOR.md).

Le Navigateur a été construit verbe par verbe, chacun vérifié en conditions
réelles contre un vrai Chromium avant d'être considéré acquis : export PDF
paramétré, géolocalisation + permissions, glisser-déposer HTML5, énumération
et pilotage de cadres (y compris JS cross-origin via monde isolé CDP),
interception réseau modificatrice (bloquer/rediriger/substituer), en-têtes/
pieds de page PDF, navigation ciblée dans un cadre, émulation d'appareil
(presets nommés), export HAR corrélé requête↔réponse avec minutages réels,
enregistrement en streaming + assemblage vidéo natif (AVI/MJPEG et
ISO-BMFF/MJPEG, sans dépendance à un encodeur C), authentification HTTP,
APNG animé pur Rust, diff visuel (codec PNG pur Rust maison), curseur
visible/animé scénarisable, diff/surlignage/fantômes DOM, rapport HTML
autonome, et une passe finale de complétude sur l'interaction/les requêtes/
les attentes/la navigation. 142 tests verts au moment de la clôture (dont 83
spécifiques au navigateur).

Fari 2.14 a aussi corrigé l'échappement `{{`/`}}` dans les chaînes
(`"{{litt}}"` → `{litt}`), qui débloquait au passage le JS à accolades dans
`executa`.
