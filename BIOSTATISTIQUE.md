# Médecine en Fari : biostatistique

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu cette page ni ses fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Ce que vaut un test, un jugement ou une méthode de mesure ; comparer des
groupes ; lien entre deux mesures ; durées de survie ; nombre de sujets d'une
étude ; synthèse de plusieurs études ; modèles de plusieurs facteurs ; risques
concurrents ; figures.
Les règles communes
(unités, cases à zéro, intervalles) et les autres pages sont dans
[`MEDECINE.md`](MEDECINE.md).

- [Performance d'un test](#performance-dun-test)
- [Valeurs prédictives](#valeurs-prédictives)
- [Courbe ROC](#courbe-roc)
- [Accord de deux juges](#accord-de-deux-juges)
- [Accord de plusieurs juges](#accord-de-plusieurs-juges)
- [Concordance de deux mesures](#concordance-de-deux-mesures)
- [Corrélation intraclasse](#corrélation-intraclasse)
- [Questionnaire](#questionnaire)
- [Test de McNemar](#test-de-mcnemar)
- [Quel test pour comparer des groupes ?](#quel-test-pour-comparer-des-groupes-)
- [Tableaux d'effectifs](#tableaux-deffectifs)
- [Test de Mann et Whitney](#test-de-mann-et-whitney)
- [Test de Wilcoxon](#test-de-wilcoxon)
- [Analyse de variance](#analyse-de-variance)
- [Test de Kruskal et Wallis](#test-de-kruskal-et-wallis)
- [Plusieurs comparaisons](#plusieurs-comparaisons)
- [Corrélation](#corrélation)
- [Taille d'un effet](#taille-dun-effet)
- [Courbe de survie](#courbe-de-survie)
- [Test du log-rank](#test-du-log-rank)
- [Rapport des risques instantanés](#rapport-des-risques-instantanés)
- [Combien de sujets ?](#combien-de-sujets-)
- [Synthèse d'études](#synthèse-détudes)
- [Biais de publication](#biais-de-publication)
- [Régression à plusieurs facteurs](#régression-à-plusieurs-facteurs)
- [Régression logistique](#régression-logistique)
- [Régression de Poisson](#régression-de-poisson)
- [Modèle de Cox](#modèle-de-cox)
- [Risques concurrents](#risques-concurrents)
- [Figures](#figures)
- [Unités de chaque argument](#unités-de-chaque-argument)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur. **Toutes les données sont inventées**, sauf celles reprises d'une
publication, qui est alors citée.

## Performance d'un test

`performance_test({"vp", "fn", "fp", "vn"})` : ce que vaut un test quand on
sait déjà, par un test de référence, qui est malade.

|              | malade              | non malade          |
|--------------|---------------------|---------------------|
| test positif | `vp` vrais positifs | `fp` faux positifs  |
| test négatif | `fn` faux négatifs  | `vn` vrais négatifs |

> Formules : sensibilité = VP / (VP + FN) ; spécificité = VN / (VN + FP) ;
> intervalles du score de Wilson (1927), sans correction de continuité.

```
quet t <- performance_test({"vp": 231, "fn": 27, "fp": 32, "vn": 54})
dist t["sensibilite"]                            # → 89.53 %
dist t["intervalle_sensibilite"]                 # → [85.20 %, 92.71 %]
dist t["specificite"]                            # → 62.79 %
dist t["intervalle_specificite"]                 # → [52.23 %, 72.25 %]
dist performance_test({"vp": 0, "fn": 0, "fp": 32, "vn": 54})   # → ✦ aucun malade (vp + fn = 0)
```

Ces effectifs sont ceux d'Altman et Bland (1994), qui trouvent 0,90 et
0,63.

Le résultat contient aussi les deux **rapports de vraisemblance** : combien
de fois un résultat positif (`rv_positif`), ou négatif (`rv_negatif`), est
plus fréquent chez les malades que chez les autres.

> Formules : RV+ = sensibilité / (1 − spécificité) ;
> RV− = (1 − sensibilité) / spécificité ; intervalles de Simel et al.
> (1991), par le logarithme.

```
quet t <- performance_test({"vp": 670, "fn": 74, "fp": 202, "vn": 640})
dist t["rv_positif"]                             # → 3.75373
dist t["intervalle_rv_positif"]                  # → [3.32069, 4.24323]
dist t["rv_negatif"]                             # → 0.130855
quet z <- performance_test({"vp": 40, "fn": 10, "fp": 0, "vn": 50})
dist z["rv_positif"]                             # → nul
dist z["indefinis"]                              # → ["rapport de vraisemblance positif indéfini : aucun faux positif (division par zéro)"]
```

Les effectifs de `t` sont ceux de l'aide du paquet R epiR, qui trouve 3,75
(3,32 à 4,24). L'intervalle de Simel est le même calcul que celui de Katz
pour le risque relatif de
[`comparer_risques`](EPIDEMIOLOGIE.md#comparer-des-risques) : dans les deux
cas, on divise une proportion par une autre.

**Limites.** Le résultat dépend de la qualité du test de référence et du
groupe étudié : le même test peut donner d'autres valeurs chez des
personnes plus ou moins gravement malades. La sensibilité n'est **pas** la
probabilité d'être malade quand le test est positif : voir ci-dessous. Avec
très peu de faux positifs ou de faux négatifs, l'intervalle d'un rapport de
vraisemblance est peu fiable.

Sources : Altman et Bland, BMJ, 1994, 308:1552 ; Wilson, 1927 ; Simel et
al., 1991.

## Valeurs prédictives

`valeurs_predictives({"sensibilite", "specificite", "prevalence"})` : parmi
les personnes positives, quelle part est malade (`vpp`) ; parmi les
négatives, quelle part ne l'est pas (`vpn`).

> Formules (Bayes), avec Se, Sp et la prévalence p :
> VPP = Se·p / (Se·p + (1 − Sp)·(1 − p)) ;
> VPN = Sp·(1 − p) / (Sp·(1 − p) + (1 − Se)·p)

```
dist valeurs_predictives({"sensibilite": 90 %, "specificite": 95 %, "prevalence": 50 %})   # → {vpp: 94.74 %, vpn: 90.48 %, indefinis: []}
dist valeurs_predictives({"sensibilite": 90 %, "specificite": 95 %, "prevalence": 1 %})    # → {vpp: 15.38 %, vpn: 99.89 %, indefinis: []}
dist valeurs_predictives({"sensibilite": 90 %, "specificite": 100 %, "prevalence": 0 %})["indefinis"]   # → ["valeur prédictive positive indéfinie : avec ces données, aucun résultat n'est positif (division par zéro)"]
dist valeurs_predictives({"sensibilite": 90, "specificite": 95, "prevalence": 1})   # → ✦ écrire 90 % ou 0.9
```

**Limites.** Le même test donne des valeurs très différentes selon la
prévalence, comme le montrent les deux premières lignes : la prévalence
doit être celle du groupe testé. Le résultat décrit un groupe, pas une
personne. Il n'y a pas d'intervalle de confiance ; si les trois données ont
une incertitude (`90 ± 2 %`), elle est propagée.

Source : Altman et Bland, BMJ, 1994, 309:102.

## Courbe ROC

`courbe_roc({"malades": [...], "non_malades": [...]}, {"sens": "haut"})` :
ce que vaut une **mesure** (un dosage, un score) pour séparer deux groupes
déjà connus, quel que soit le seuil choisi.

Pour chaque valeur observée, prise comme seuil, une personne est
« positive » si sa valeur l'atteint. La courbe relie les points
(`faux_positifs`, `sensibilites`), où `faux_positifs` est 1 − spécificité.

> Formule : `aire` = probabilité qu'un malade pris au hasard ait une valeur
> plus haute qu'un non-malade pris au hasard, une égalité comptant pour ½.
> C'est aussi l'aire sous la courbe, par trapèzes. Intervalle : aire ±
> z × erreur-type de DeLong et al. (1988).

```
quet r <- courbe_roc({"malades": [7, 9, 4, 6], "non_malades": [2, 5, 3, 6]})
dist r["aire"]                                   # → 0.84375
dist r["intervalle"]                             # → [0.54789, 1.0]
dist r["seuils"]                                 # → [nul, 9.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0]
dist r["sensibilites"]                           # → [0.0, 0.25, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0]
dist r["faux_positifs"]                          # → [0.0, 0.0, 0.0, 0.25, 0.5, 0.5, 0.75, 1.0]
dist r["remarques"]                              # → ["borne haute de l'intervalle de l'aire arrêtée à 1 : le calcul donne 1.14, une valeur impossible — échantillon trop petit ou valeur trop proche de la limite pour cette méthode"]
```

Le premier seuil est `nul` : c'est le point (0, 0), où personne n'est
positif. Une aire de 0,5 veut dire que la mesure ne sépare pas les groupes,
1 qu'elle les sépare entièrement. Pour placer les points sur un graphique :
`nuage(r["faux_positifs"], r["sensibilites"])`.

Si ce sont les valeurs **basses** qui vont avec la maladie, il faut le dire
avec `{"sens": "bas"}` : une personne est alors « positive » si sa valeur
est au plus égale au seuil. Fari ne retourne jamais la courbe de lui-même :
une aire plus petite que 0,5 est affichée telle quelle.

```
quet basses <- {"malades": [2.1 g/L, 3.0 g/L, 2.6 g/L], "non_malades": [3.4 g/L, 410 mg/dL, 2.8 g/L]}
dist courbe_roc(basses)["aire"]                  # → 0.111111
dist courbe_roc(basses, {"sens": "bas"})["aire"]   # → 0.888889
dist courbe_roc({"malades": [2.1 g/L, 3.0 g/L], "non_malades": [3.4, 4.1]})   # → ✦ les mesures n'ont pas toutes une unité
```

**Limites.** Fari ne propose aucun seuil : le choix dépend de ce que coûte
une erreur dans un sens ou dans l'autre, pas seulement de la courbe.
L'intervalle est une approximation pour de grands groupes. Avec de petits
groupes ou une aire proche de 0 ou de 1, il peut dépasser ces valeurs :
Fari l'arrête alors à 0 ou à 1 et le dit dans `remarques`. Quand les
groupes sont entièrement séparés, il n'existe pas (`nul`) : une erreur-type
de zéro ne veut pas dire que le résultat est certain. Une aire calculée sur
les données qui ont servi à construire un score est trop optimiste.

Sources : Hanley et McNeil, 1982 (sens de l'aire) ; DeLong, DeLong et
Clarke-Pearson, 1988 (intervalle). Les tests de Fari retrouvent leurs
données sur 43 patientes, publiées avec les résultats dans la documentation
de SAS : 0,7366 (0,5549 à 0,9182) pour l'albumine.

## Accord de deux juges

`accord_kappa(tableau)` ou `accord_kappa(premier, second)` : deux
personnes, ou deux méthodes, classent les mêmes sujets ; sont-elles
d'accord **plus que par hasard** ?

Le tableau est carré : une ligne par catégorie du premier juge, une colonne
par catégorie du second, dans le même ordre. Avec deux listes, il faut un
avis de chaque juge par sujet.

> Formule (Cohen, 1960) : κ = (accord observé − accord dû au hasard) /
> (1 − accord dû au hasard). Intervalle : κ ± z × erreur-type de Fleiss,
> Cohen et Everitt (1969).

```
quet k <- accord_kappa([[10, 4, 1, 0], [5, 10, 12, 2], [2, 4, 12, 5], [0, 2, 6, 13]])
dist [k["accord_observe"], k["accord_hasard"]]   # → [51.14 %, 25.41 %]
dist k["kappa"]                                  # → 0.344875
dist k["intervalle"]                             # → [0.20298, 0.48677]
dist accord_kappa(["oui", "non", "oui", "oui"], ["oui", "non", "non", "oui"])["kappa"]   # → 0.5
```

Ce tableau vient de la documentation de SAS (deux dermatologues), qui
trouve 0,3449 (0,2030 à 0,4868).

Quand les catégories ont un ordre (léger, moyen, fort), un petit désaccord
peut compter moins qu'un grand. C'est le **kappa pondéré** (Cohen, 1968),
avec i et j les places des deux avis et k le nombre de catégories :

| `"poids"` | Poids d'un désaccord |
|-----------|----------------------|
| `"aucun"` (par défaut) | 0 : tous les désaccords se valent |
| `"lineaire"` | 1 − \|i − j\| / (k − 1) |
| `"quadratique"` | 1 − ((i − j) / (k − 1))² |

```
quet peau <- [[10, 4, 1, 0], [5, 10, 12, 2], [2, 4, 12, 5], [0, 2, 6, 13]]
dist accord_kappa(peau, {"poids": "lineaire"})["kappa"]      # → 0.50816
dist accord_kappa(peau, {"poids": "quadratique"})["kappa"]   # → 0.660723
quet degres <- ["léger", "moyen", "fort"]
dist accord_kappa(["léger", "fort", "moyen"], ["léger", "moyen", "moyen"], {"poids": "lineaire", "categories": degres})["kappa"]   # → 0.571429
dist accord_kappa(["léger", "fort"], ["léger", "moyen"], {"poids": "lineaire"})   # → ✦ l'ordre des catégories compte
```

Avec des avis en nombres, la distance entre deux catégories est celle des
nombres.

**Limites.** Kappa dépend de la fréquence des catégories : deux juges
presque toujours d'accord peuvent avoir un kappa bas quand une catégorie
est rare (Feinstein et Cicchetti, 1990). Il faut donc lire aussi l'accord
observé, et ne pas comparer les kappas d'études différentes. Le kappa
pondéré dépend des poids : les annoncer. Fari ne traduit pas kappa en mots
(« bon », « faible ») : ces échelles sont arbitraires. L'intervalle est une
approximation pour de grands échantillons ; il n'existe pas quand l'accord
est parfait. Si les deux juges n'emploient qu'une seule catégorie, kappa
est indéfini (`nul`).

Sources : Cohen, 1960 et 1968 ; Fleiss, Cohen et Everitt, 1969 ; Feinstein
et Cicchetti, 1990.

## Accord de plusieurs juges

`accord_juges(avis)` : au moins deux juges classent les mêmes sujets ;
sont-ils d'accord **plus que par hasard** ? Une ligne par sujet, une colonne
par juge (ou un dictionnaire : une liste par juge). Un avis manquant s'écrit
`nul`. Fari donne deux coefficients, qui valent 1 pour un accord parfait et 0
pour l'accord du hasard : le **kappa de Fleiss** et l'**alpha de
Krippendorff**.

> Formules : accord observé = part des paires d'avis semblables, en moyenne
> sur les sujets ; accord dû au hasard = Σ (part de chaque catégorie)² ;
> κ = (observé − hasard) / (1 − hasard). Alpha a la même forme, mais compte
> les paires d'avis au lieu des sujets et corrige la petite taille de
> l'échantillon. Intervalles : coefficient ± t × erreur-type de Gwet (2008,
> 2021), avec t de Student à (sujets − 1) degrés de liberté.

```
quet avis <- [[1, 1, nul, 1], [2, 2, 3, 2], [3, 3, 3, 3], [3, 3, 3, 3], [2, 2, 2, 2], [1, 2, 3, 4], [4, 4, 4, 4], [1, 1, 2, 1], [2, 2, 2, 2], [nul, 5, 5, 5], [nul, nul, 1, 1], [nul, nul, 3, nul]]
quet a <- accord_juges(avis)
dist [a["sujets"], a["juges"], a["avis"]]        # → [12, 4, 41]
dist [a["accord_observe"], a["accord_hasard"]]   # → [81.82 %, 23.87 %]
dist [a["kappa"], a["intervalle"]]               # → [0.761169, [0.424376, 1.0]]
dist a["alpha"]                                  # → 0.743421
dist accord_juges(avis, {"poids": "quadratique"})["kappa"]   # → 0.864935
```

Ces douze sujets viennent de la documentation du paquet R irrCAC, qui trouve
0,76117 (0,424 à 1), et 0,86494 avec les poids quadratiques. Les poids sont
ceux du [kappa pondéré](#accord-de-deux-juges) ; avec des mots, l'ordre des
catégories se donne dans `categories`.

Quand on connaît seulement le **nombre** d'avis par catégorie, une ligne par
sujet et une colonne par catégorie :

```
quet patients <- [[0, 0, 0, 6, 0], [0, 3, 0, 0, 3], [0, 1, 4, 0, 1], [0, 0, 0, 0, 6], [0, 3, 0, 3, 0], [2, 0, 4, 0, 0], [0, 0, 4, 0, 2], [2, 0, 3, 1, 0], [2, 0, 0, 4, 0], [0, 0, 0, 0, 6], [1, 0, 0, 5, 0], [1, 1, 0, 4, 0], [0, 3, 3, 0, 0], [1, 0, 0, 5, 0], [0, 2, 0, 3, 1]]
quet p <- accord_juges(patients, {"donnees": "effectifs"})
dist [p["kappa"], p["intervalle"]]               # → [0.413926, [0.239785, 0.588068]]
dist [p["alpha"], p["intervalle_alpha"]]         # → [0.420438, [0.243639, 0.597238]]
dist accord_juges([["oui", nul], [nul, "non"]])  # → ✦ aucun sujet n'a au moins deux avis
```

Quinze patients classés chacun par six psychiatres (même documentation, qui
trouve les mêmes nombres).

**Limites.** Comme le kappa de deux juges, ces coefficients baissent quand
une catégorie est rare : lire aussi l'accord observé. Zapf et al. (2016)
conseillent l'alpha quand des avis manquent ou que les catégories ont un
ordre. L'intervalle demande assez de sujets : dans nos simulations, celui
annoncé à 95 % contient la vraie valeur 93 à 96 fois sur 100 avec 30 à 100
sujets ; avec 10 sujets et une catégorie rare, celui de kappa descend à 75.
L'intervalle vaut pour ces juges-là, pas pour d'autres. Il n'existe pas
quand l'accord est parfait. Avec deux juges, le kappa de Fleiss n'est pas
celui de Cohen (`accord_kappa`) : il ne distingue pas les juges.

Sources : Fleiss, 1971 ; Krippendorff, 1970 ; Hayes et Krippendorff, 2007 ;
Gwet, 2008 et 2021 ; Zapf et al., 2016.

## Concordance de deux mesures

`concordance(première, seconde)` : deux méthodes mesurent la même chose
chez les mêmes sujets ; **de combien** diffèrent-elles ? C'est l'analyse de
Bland et Altman.

> Formules, avec d = première − seconde pour chaque sujet : biais = moyenne
> des d ; limites de concordance = biais ± 1,96 × écart type des d.
> Intervalles : biais ± t·s/√n ; chaque limite ± t·√(3s²/n), avec t de
> Student à n − 1 degrés de liberté.

```
quet wright <- [494, 395, 516, 434, 476, 557, 413, 442, 650, 433, 417, 656, 267, 478, 178, 423, 427]
quet mini <- [512, 430, 520, 428, 500, 600, 364, 380, 658, 445, 432, 626, 260, 477, 259, 350, 451]
quet c <- concordance([x * 1 L/min por cadhuna x in wright], [x * 1 L/min por cadhuna x in mini])
dist c["biais"]                                  # → -2.118 L/min
dist c["intervalle_biais"]                       # → [-22.05 L/min, 17.81 L/min]
dist c["ecart_type"]                             # → 38.77 L/min
dist c["limites"]                                # → [-78.10 L/min, 73.86 L/min]
dist c["intervalle_limite_basse"]                # → [-112.6 L/min, -43.58 L/min]
dist c["intervalle_limite_haute"]                # → [39.34 L/min, 108.4 L/min]
```

Ce sont les débits de pointe de 17 personnes de l'article de Bland et
Altman (1986) : biais −2,1 (−22,0 à 17,8). Leurs limites, −79,7 et 75,5,
sont un peu plus larges parce qu'ils arrondissent 1,96 à 2.

Environ 95 % des différences sont attendues entre les deux limites. Pour le
graphique habituel, le résultat contient les `moyennes` et les
`differences` : `nuage(c["moyennes"], c["differences"])`.

**Limites.** Fari ne dit pas si les deux méthodes sont interchangeables :
cela dépend de la différence qui serait gênante en pratique, à fixer avant
de mesurer. Le calcul suppose des différences réparties à peu près selon la
loi normale, et un écart qui ne change pas avec la taille de la mesure : à
vérifier sur le graphique. Il faut **une** paire par sujet, pas plusieurs.
Les intervalles des limites sont l'approximation de Bland et Altman (1986),
trop optimiste pour les petits échantillons : selon Carkeet et Goh (2018),
sous 76 sujets pour les bornes extérieures et sous 490 pour les bornes
intérieures. La corrélation ne remplace pas cette analyse : deux méthodes
très corrélées peuvent donner des valeurs très différentes.

Sources : Bland et Altman, 1986 ; Giavarina, 2015 (second exemple vérifié) ;
Carkeet et Goh, 2018 (limites).

## Corrélation intraclasse

`correlation_intraclasse(mesures)` : plusieurs juges, appareils ou jours
mesurent les mêmes sujets ; **quelle part des écarts vient vraiment des
sujets**, et combien vaut l'erreur d'une mesure ? Une ligne par sujet, une
colonne par juge (ou un dictionnaire : une liste par juge).

| `"modele"` | Question | Nom usuel |
|------------|----------|-----------|
| `"accord"` (par défaut) | Tous les juges donnent-ils la même valeur ? | ICC(2,1), ICC(A,1) |
| `"coherence"` | Rangent-ils les sujets pareil, à un décalage près ? | ICC(3,1), ICC(C,1) |
| `"un_facteur"` | Chaque sujet a d'autres juges que les autres | ICC(1,1) |

> Formules (Shrout et Fleiss, 1979), avec n sujets, k juges et les carrés
> moyens de l'analyse de variance : S entre sujets, J entre juges, E le
> reste, D dans les sujets.
> Accord : (S − E) / (S + (k − 1)·E + k·(J − E)/n) ; cohérence :
> (S − E) / (S + (k − 1)·E) ; un facteur : (S − D) / (S + (k − 1)·D).
> `icc_moyenne` est celle de la moyenne des k mesures.

```
quet notes <- [[9, 2, 5, 8], [6, 1, 3, 2], [8, 4, 6, 8], [7, 1, 2, 6], [10, 5, 6, 9], [6, 2, 4, 7]]
quet i <- correlation_intraclasse(notes)
dist [i["icc"], i["intervalle"]]                 # → [0.289764, [0.0187865, 0.761084]]
dist [i["icc_moyenne"], i["intervalle_moyenne"]]   # → [0.620051, [0.0711368, 0.927232]]
dist correlation_intraclasse(notes, {"modele": "coherence"})["icc"]    # → 0.714841
dist correlation_intraclasse(notes, {"modele": "un_facteur"})["icc"]   # → 0.165742
dist i["moyennes"]                               # → [7.667, 2.500, 4.333, 6.667]
```

Ce sont les six sujets et quatre juges de l'article de Shrout et Fleiss, qui
trouve 0,29, 0,71 et 0,17. Les juges rangent les sujets à peu près pareil
(cohérence), mais leurs moyennes vont de 2,5 à 7,7 : l'accord est bas.

L'**erreur de mesure** est dans l'unité de la mesure. Le **changement
détectable** est l'écart entre deux mesures d'un même sujet que l'erreur
seule dépasse rarement (5 fois sur 100 au niveau 95 %).

> Formules : erreur = √(variance des juges + E) pour l'accord, √E pour la
> cohérence, √D pour un facteur ; changement détectable = z × √2 × erreur.

```
quet tension <- {"matin": [120 mmHg, 135 mmHg, 110 mmHg, 142 mmHg, 128 mmHg, 117 mmHg], "soir": [118 mmHg, 131 mmHg, 113 mmHg, 140 mmHg, 131 mmHg, 116 mmHg]}
quet t <- correlation_intraclasse(tension)
dist t["icc"]                                    # → 0.971928
dist [t["erreur_mesure"], t["changement_detectable"]]   # → [2.037 mmHg, 5.647 mmHg]
dist correlation_intraclasse([[1, 2], [3, nul]])   # → ✦ juge 2, valeur 2 : nul
```

**Limites.** L'icc dépend des sujets choisis : la même erreur de mesure donne
un icc élevé chez des sujets très différents et bas chez des sujets
semblables (de Vet et al., 2006). Il ne se compare donc pas d'un groupe à
l'autre ; l'erreur de mesure, elle, décrit l'appareil. Annoncer toujours le
modèle : sur les mêmes notes, il fait passer l'icc de 0,17 à 0,71.
`icc_moyenne` ne vaut que si l'on se servira vraiment de la moyenne de k
mesures. Un changement plus grand que le changement détectable n'est pas
forcément important pour la personne. Un icc négatif est laissé tel quel :
c'est une estimation très imprécise de 0. Les intervalles supposent des
écarts répartis selon la loi normale. Fari ne traduit pas l'icc en mots.

Sources : Shrout et Fleiss, 1979 ; McGraw et Wong, 1996 ; de Vet et al.,
2006 ; Mokkink et al., 2023 ; Koo et Li, 2016 ; Weir, 2005.

## Questionnaire

`alpha_cronbach(reponses)` : on additionne les réponses à plusieurs questions
pour faire un score ; **varient-elles ensemble** ? Une ligne par personne, une
colonne par question (ou un dictionnaire : une liste par question).

> Formule (Cronbach, 1951), avec k questions : α = k / (k − 1) × (1 − somme
> des variances des questions / variance du total). Intervalle de Feldt
> (1965), par la loi de Fisher.

```
quet reponses <- [[4, 5, 3, 4], [2, 3, 2, 3], [5, 5, 4, 4], [3, 2, 3, 1], [4, 4, 5, 5], [1, 2, 2, 3], [3, 4, 3, 3], [5, 4, 5, 4]]
quet c <- alpha_cronbach(reponses)
dist [c["alpha"], c["intervalle"]]               # → [0.885457, [0.659964, 0.974272]]
dist c["alpha_sans"]                             # → [0.825427, 0.843902, 0.852327, 0.883969]
dist c["correlations_reste"]                     # → [0.822785, 0.775791, 0.752764, 0.663808]
quet envers <- alpha_cronbach({"dort bien": [4, 2, 5, 3], "en forme": [5, 3, 5, 2], "fatigue": [1, 4, 1, 4]})
dist envers["alpha"]                             # → -9.81818
dist longueur(envers["remarques"])               # → 3
```

`alpha_sans` est l'alpha obtenu en retirant chaque question, et
`correlations_reste` la corrélation de chaque question avec le total des
autres. Une question posée à l'envers (« fatigue » ici) varie en sens inverse
et peut rendre alpha négatif : Fari le signale dans `remarques` et ne retourne
pas les réponses lui-même. Il faut le faire avant, par exemple `6 - x` pour
des notes de 1 à 5.

**Limites.** Alpha augmente avec le nombre de questions, même peu liées, et ne
prouve pas qu'elles mesurent **une seule** chose (Tavakol et Dennick, 2011).
Un alpha très élevé peut venir de questions qui se répètent. Il ne dit pas si
le questionnaire mesure ce qu'il prétend mesurer, ni s'il donne le même score
un autre jour (voir la [corrélation
intraclasse](#corrélation-intraclasse)). Retirer des questions pour faire
monter alpha sur les mêmes réponses donne un résultat trop beau : à vérifier
sur d'autres personnes. L'intervalle suppose des réponses réparties à peu près
selon la loi normale. Fari ne dit pas si un alpha est « suffisant ».

Sources : Cronbach, 1951 ; Feldt, 1965 ; Feldt, Woodruff et Salih, 1987 ;
Tavakol et Dennick, 2011.

## Test de McNemar

`test_mcnemar({"oui_oui", "oui_non", "non_oui", "non_non"})` : deux
réponses oui/non **par sujet** (deux tests, ou avant et après) ; la part de
« oui » change-t-elle ? `oui_non` compte les sujets qui ont répondu oui la
première fois, non la seconde.

> Formules, avec b = `oui_non`, c = `non_oui` et n paires :
> χ² = (b − c)² / (b + c), à 1 degré de liberté ;
> différence des proportions = (b − c) / n ; intervalle de la méthode 10 de
> Newcombe pour données appariées (1998, Stat Med 17:2635).

```
quet m <- test_mcnemar({"oui_oui": 59, "oui_non": 6, "non_oui": 16, "non_non": 80})
dist [m["premiere"], m["seconde"]]               # → [40.37 %, 46.58 %]
dist m["difference"]                             # → -6.211 %
dist m["intervalle_difference"]                  # → [-11.86 %, -0.4625 %]
dist m["khi2"]                                   # → 4.54545
dist m["p_valeur"]                               # → 0.0330063
dist m["p_mi"]                                   # → 0.0346897
dist test_mcnemar({"oui_oui": 5, "oui_non": 0, "non_oui": 0, "non_non": 9})["indefinis"]   # → ["test de McNemar indéfini : aucune paire en désaccord (oui_non = non_oui = 0, division par zéro)"]
```

Cet exemple est dans Fagerland et al. (2013), qui trouvent 0,033 et 0,035.

Le résultat contient **deux valeurs p**. `p_valeur` vient de la loi du
khi-deux, sans correction de continuité. `p_mi` (« mi-p ») vient de la loi
binomiale, où le résultat observé ne compte que pour moitié. Fagerland et
al. ont comparé les variantes du test dans 9 595 situations. La mi-p n'a
jamais dépassé le risque d'erreur annoncé, et ils la recommandent toujours.
`p_valeur` le dépasse souvent, mais de peu. La version exacte et la version
avec correction de continuité sont trop prudentes : Fari ne les donne pas.

La méthode 10 de Newcombe pour données appariées **contient une correction
de continuité** : dans la corrélation entre les deux réponses, n/2 est
retiré du numérateur quand il est positif. Elle fait partie de la méthode
publiée ; Fari ne l'ajoute pas de lui-même.

**Limites.** Seuls les sujets qui changent de réponse comptent dans le
test : sans eux, il est indéfini. Une différence n'est pas forcément grande
parce que p est petit : lire aussi l'intervalle. Entre « avant » et
« après », autre chose que ce qu'on étudie peut avoir changé. Fari n'écrit
pas « significatif ».

Sources : McNemar, 1947 ; Fagerland, Lydersen et Laake, 2013 ; Newcombe,
1998 (17:2635).

## Quel test pour comparer des groupes ?

| Données | Deux groupes | Plus de deux groupes | Les mêmes sujets, deux fois |
|---------|--------------|----------------------|-----------------------------|
| réponses oui/non, catégories | [`test_fisher`](#tableaux-deffectifs), [`test_khi2`](#tableaux-deffectifs) | [`test_fisher`](#tableaux-deffectifs), [`test_khi2`](#tableaux-deffectifs) | [`test_mcnemar`](#test-de-mcnemar) |
| mesures, par les moyennes | `test_student` ([`DONNEES.md`](DONNEES.md)) | [`anova`](#analyse-de-variance) | `test_student`, apparié |
| mesures, par les rangs | [`test_mann_whitney`](#test-de-mann-et-whitney) | [`test_kruskal_wallis`](#test-de-kruskal-et-wallis) | [`test_wilcoxon`](#test-de-wilcoxon) |

Tous rendent une **valeur p** : la probabilité d'obtenir, par le seul
hasard, des données au moins aussi éloignées de « aucune différence » que
celles observées. Ce n'est ni la probabilité que les groupes soient
identiques, ni la taille de la différence. Fari n'écrit pas
« significatif » : il donne le nombre, et quand c'est possible la
différence avec son intervalle. Plus on fait de tests sur les mêmes
données, plus il est probable que l'un d'eux donne un petit p par hasard :
voir [plusieurs comparaisons](#plusieurs-comparaisons).

## Tableaux d'effectifs

`test_fisher(tableau)` et `test_khi2(tableau)` : une ligne par groupe, une
colonne par réponse ; la répartition des réponses est-elle la même dans
tous les groupes ? Le premier est exact, le second est une approximation
pour de grands effectifs.

> Fisher : parmi tous les tableaux qui ont les mêmes totaux de lignes et de
> colonnes, `p_valeur` est la probabilité de ceux qui sont au plus aussi
> probables que l'observé (loi hypergéométrique ; Freeman et Halton, 1951,
> au-delà de 2 × 2). Dans `p_mi` (« mi-p »), les tableaux exactement aussi
> probables que l'observé comptent pour moitié.
>
> Khi-deux (Pearson) : effectif attendu = total de la ligne × total de la
> colonne / total ; χ² = somme des (observé − attendu)² / attendu, à
> (lignes − 1)(colonnes − 1) degrés de liberté, sans correction de
> continuité ; V de Cramér = √(χ² / (n·(k − 1))), k étant le plus petit
> nombre de lignes ou de colonnes.

```
quet f <- test_fisher([[7, 27], [1, 33]])
dist [f["p_valeur"], f["p_mi"]]                  # → [0.0544001, 0.0296563]
dist [f["p_moins"], f["p_plus"]]                 # → [0.997544, 0.0272001]
dist test_fisher([[3, 1, 2], [0, 4, 1], [2, 0, 5]])["p_valeur"]   # → 0.0339862
quet k <- test_khi2([[20, 30, 10], [15, 25, 40]])
dist [k["khi2"], k["ddl"], k["p_valeur"]]        # → [16.6515, 2, 0.000242197]
dist k["v_cramer"]                               # → 0.344876
dist k["attendus"]                               # → [[15.0, 23.5714, 21.4286], [20.0, 31.4286, 28.5714]]
dist test_khi2([[3, 1], [1, 3]])["remarques"]    # → ["4 cases sur 4 ont un effectif attendu inférieur à 5 : la loi du khi-deux est alors une approximation moins sûre — voir test_fisher()"]
dist test_khi2([[12, 5], [0, 0]])                # → ✦ la ligne 2 est vide
```

`p_moins` et `p_plus` n'existent que pour deux lignes et deux colonnes : la
probabilité que la première case soit aussi petite ou plus petite, aussi
grande ou plus grande. Avec **deux** arguments, `test_khi2(observés,
attendus)` reste le test de conformité de
[`BIOLOGIE.md`](BIOLOGIE.md#génétique). Pour la taille de l'effet entre deux
groupes, voir [`comparer_risques`](EPIDEMIOLOGIE.md#comparer-des-risques).

**Limites.** Le test exact de Fisher est trop prudent : son p est souvent
plus grand que nécessaire, surtout avec peu de sujets. Lydersen, Fagerland
et Laake (2009) conseillent de ne presque jamais l'employer sans la mi-p.
Il demande d'essayer tous les tableaux possibles : au-delà de 2 × 2, Fari
s'arrête avec une erreur quand il y en a trop, et renvoie à `test_khi2`. Le
khi-deux est moins sûr quand des effectifs **attendus** sont petits ; la
limite habituelle de 5 vient de Cochran (1954), et Fari le dit dans
`remarques`. Ces tests supposent que chaque sujet compte une seule fois, et
ignorent l'ordre des catégories.

Sources : Fisher, 1922 et 1935 ; Freeman et Halton, 1951 ; Lydersen,
Fagerland et Laake, 2009 ; Pearson, 1900 ; Cochran, 1954.

## Test de Mann et Whitney

`test_mann_whitney(premier, second)` : deux groupes **différents** ; les
mesures de l'un sont-elles plus hautes que celles de l'autre ? Seul l'ordre
des mesures compte pour p : une valeur extrême ne pèse pas plus qu'une
autre.

> Formules : U = nombre de paires (x du premier, y du second) où x > y, une
> égalité comptant pour ½ ; `superiorite` = U / (nombre de paires).
> `decalage` (Hodges et Lehmann, 1963) = médiane de toutes les différences
> x − y. p est bilatérale : deux fois la plus petite des deux queues.

```
quet terme <- [0.80, 0.83, 1.89, 1.04, 1.45, 1.38, 1.91, 1.64, 0.73, 1.46]
quet avant <- [1.15, 0.88, 0.90, 0.74, 1.21]
quet m <- test_mann_whitney(terme, avant)
dist [m["u"], m["superiorite"]]                  # → [35.0, 0.7]
dist [m["p_valeur"], m["methode"]]               # → [0.254412, "exacte"]
dist m["decalage"]                               # → 0.3050
dist m["intervalle_decalage"]                    # → [-0.1500, 0.7600]
dist test_mann_whitney([12 g/L, 15 g/L], [130 g/dL])["decalage"]   # → -1286 g/L
```

Ces données (perméabilité d'une membrane, Hollander et Wolfe, 1973) sont
dans la documentation de R, qui trouve U = 35 et une p unilatérale de
0,1272, soit la moitié. `superiorite` est la probabilité qu'une mesure du
premier groupe dépasse une mesure du second : c'est l'aire de la
[courbe ROC](#courbe-roc).

Jusqu'à 100 mesures en tout, p est **exacte**, même avec des ex æquo : elle
vient de toutes les façons de partager les rangs observés entre les deux
groupes. Au-delà, `methode` vaut `"loi normale"` : une approximation, avec
la variance des rangs observés, sans correction de continuité.

**Limites.** Ce n'est pas une comparaison des médianes : deux groupes de
même médiane peuvent donner un petit p (Hart, 2001). `decalage` n'est la
différence entre les groupes que si leurs répartitions ont la même forme ;
ce n'est pas non plus la différence des médianes. Avec des ex æquo,
l'intervalle est approché. Avec trop peu de mesures, il n'existe pas
(`nul`), et `indefinis` le dit.

Sources : Mann et Whitney, 1947 ; Hodges et Lehmann, 1963 ; Bauer, 1972
(intervalle) ; Hart, 2001.

## Test de Wilcoxon

`test_wilcoxon(première, seconde)` : deux mesures **par sujet**, dans le
même ordre (avant et après, œil droit et œil gauche). Avec une valeur à la
place de la seconde série, chaque mesure lui est comparée.

> Formules, avec d = première − seconde : les |d| sont rangés du plus petit
> au plus grand ; `rangs_positifs` et `rangs_negatifs` sont les sommes des
> rangs des d > 0 et des d < 0. `decalage` = médiane des moyennes (dᵢ + dⱼ)/2
> de toutes les paires de sujets, chacun avec lui-même compris.

```
quet avant <- [1.83, 0.50, 1.62, 2.48, 1.68, 1.88, 1.55, 3.06, 1.30]
quet apres <- [0.878, 0.647, 0.598, 2.05, 1.06, 1.29, 1.06, 3.14, 1.29]
quet w <- test_wilcoxon(avant, apres)
dist [w["rangs_positifs"], w["rangs_negatifs"]]  # → [40.0, 5.0]
dist [w["p_valeur"], w["methode"]]               # → [0.0390625, "exacte"]
dist w["decalage"]                               # → 0.4600
dist w["intervalle_decalage"]                    # → [0.01000, 0.7860]
dist test_wilcoxon([1, 2, 3, 5], [1, 1, 1, 1])["remarques"]   # → ["1 différence nulle, gardée dans les rangs (Pratt) : l'autre façon de compter donne une autre valeur p (option « zeros »)"]
dist test_wilcoxon([1, 2, 3], [1, 2])            # → ✦ 3 mesures dans la première série et 2 dans la seconde
```

Ce sont neuf personnes suivies avant et après un entretien (Hollander et
Wolfe, 1973), encore dans la documentation de R : 40 et une p unilatérale
de 0,01953.

**Différences nulles.** Il y a deux façons de les compter. Par défaut, comme
R depuis sa version 4.6, elles gardent leur place dans les rangs mais
n'entrent dans aucune des deux sommes (Pratt, 1959). Avec
`{"zeros": "ecartes"}`, elles sont retirées avant (Wilcoxon). Fari dit
toujours combien il y en a. La loi est exacte jusqu'à 200 sujets, ex æquo
compris.

**Limites.** Le calcul suppose des différences réparties symétriquement
autour de leur centre. Avec cinq sujets ou moins, p ne peut pas descendre
sous 0,05, quelles que soient les mesures. Avec des différences égales ou
nulles, l'intervalle est approché.

Sources : Wilcoxon, 1945 ; Pratt, 1959 ; Hodges et Lehmann, 1963 ; Bauer,
1972.

## Analyse de variance

`anova(groupes)` : les moyennes de plusieurs groupes différents sont-elles
égales ? Les groupes sont nommés (`{"A": [...], "B": [...]}`) ou non
(`[[...], [...]]`).

> Formules, avec k groupes, n mesures, et mᵢ, sᵢ, nᵢ d'un groupe :
> `carres_groupes` = Σ nᵢ(mᵢ − m)² ; `carres_residu` = somme des carrés des
> écarts de chaque mesure à la moyenne de son groupe ;
> F = (carres_groupes / (k − 1)) / (carres_residu / (n − k)) ;
> η² = carres_groupes / (somme des deux) ;
> ω² = (carres_groupes − (k − 1) s²) / (somme des deux + s²), avec
> s² = carres_residu / (n − k).
> `f_welch` : test de Welch (1951), qui pèse chaque groupe par nᵢ / sᵢ² et
> ne suppose pas les écarts types égaux.

```
quet a <- anova({"1": [6.9, 5.4, 5.8, 4.6, 4.0], "2": [8.3, 6.8, 7.8, 9.2, 6.5], "3": [8.0, 10.5, 8.1, 6.9, 9.3]})
dist [arrondir(m, 2) por cadhuna m in a["moyennes"]]   # → [5.34, 7.72, 8.56]
dist [a["f"], a["ddl_groupes"], a["ddl_residu"]]       # → [9.59111, 2, 12]
dist [a["p_valeur"], a["eta2"], a["omega2"]]           # → [0.00324822, 0.615165, 0.533904]
dist [a["f_welch"], a["ddl_welch"], a["p_welch"]]      # → [9.02374, 7.93024, 0.0090514]
dist anova([[1, 1], [2, 2]])["indefinis"]              # → ["F et omega2 indéfinis : dans chaque groupe, toutes les mesures sont égales (division par zéro)", "test de Welch indéfini : groupe 1 sans dispersion (écart type nul)"]
```

Cet exemple vient du manuel de statistique du NIST, qui trouve F = 9,59 et
p = 0,00325. Avec deux groupes, F est le carré du t de Student, et
`p_welch` la valeur p de `test_student`.

**Limites.** Un petit p dit que les moyennes ne sont pas toutes égales, pas
**laquelle** diffère : voir
[comparer les groupes deux à deux](#comparer-les-groupes-deux-à-deux).
`p_valeur` suppose des écarts types proches ; `p_welch` non. Les deux supposent des mesures réparties à peu près selon la
loi normale dans chaque groupe, surtout quand ils sont petits. η² est trop
optimiste pour les petits échantillons ; ω² l'est moins, et peut être
négatif quand les groupes diffèrent très peu : Fari le laisse tel quel. Un groupe d'une seule mesure compte
dans F, mais rend le test de Welch indéfini.

Sources : NIST/SEMATECH, 7.4.3 ; Welch, 1951.

## Test de Kruskal et Wallis

`test_kruskal_wallis(groupes)` : comme `anova`, mais avec les rangs. C'est
aussi `test_mann_whitney` étendu à plus de deux groupes.

> Formules, avec rᵢ le rang moyen d'un groupe et N mesures en tout :
> H = 12 / (N(N + 1)) × Σ nᵢ(rᵢ − (N + 1)/2)², divisé par la correction des
> ex æquo 1 − Σ(t³ − t)/(N³ − N). p vient de la loi du khi-deux à
> (groupes − 1) degrés de liberté.

```
quet h <- test_kruskal_wallis([[2.9, 3.0, 2.5, 2.6, 3.2], [3.8, 2.7, 4.0, 2.4], [2.8, 3.4, 3.7, 2.2, 2.0]])
dist [h["h"], h["ddl"], h["p_valeur"]]           # → [0.771429, 2, 0.679965]
dist h["rangs_moyens"]                           # → [7.2, 9.0, 6.6]
dist h["remarques"]                              # → ["1 groupe de moins de 5 valeurs : la loi du khi-deux est alors une approximation moins sûre"]
```

Ces données (Hollander et Wolfe, 1973) sont dans la documentation de R, qui
trouve 0,7714 et 0,68.

**Limites.** p est toujours une approximation, moins sûre quand un groupe a
moins de 5 valeurs : Fari le dit dans `remarques`. Un petit p ne dit pas
quel groupe diffère : voir `comparer_deux_a_deux` avec la méthode `"dunn"`. Comme pour Mann et Whitney, ce n'est pas une
comparaison des médianes.

Sources : Kruskal et Wallis, 1952 ; NIST/SEMATECH, 7.4.1 (Fari retrouve son
exemple ; le NIST donne H = 13,678 sans la correction des ex æquo, 13,690
avec).

## Plusieurs comparaisons

Avec 20 comparaisons là où rien ne diffère, il y a 64 chances sur 100
qu'au moins une donne p < 0,05 (1 − 0,95²⁰, si elles sont indépendantes).
Deux fonctions en tiennent compte : l'une compare des groupes deux à deux,
l'autre corrige des valeurs p déjà calculées.

### Comparer les groupes deux à deux

`comparer_deux_a_deux(groupes)` : après `anova` ou `test_kruskal_wallis`,
**quels** groupes diffèrent, et de combien ? Les groupes se donnent comme
pour `anova`.

| `"methode"` | Compare | Suppose |
|-------------|---------|---------|
| `"tukey"` (par défaut) | les moyennes | des écarts types proches (Tukey ; Kramer pour des tailles inégales) |
| `"games_howell"` | les moyennes | rien sur les écarts types ; mieux avec au moins 6 mesures par groupe |
| `"dunn"` | les rangs moyens | rien sur la loi des mesures |

> Formules, avec k groupes, mᵢ, sᵢ, nᵢ d'un groupe et s² la variance commune
> (`carres_residu` / `ddl_residu` d'`anova`) :
> q = |mᵢ − mⱼ| / √(V/2), avec V = s²(1/nᵢ + 1/nⱼ) pour Tukey et Kramer, et
> V = sᵢ²/nᵢ + sⱼ²/nⱼ (degrés de liberté de Welch) pour Games et Howell.
> p et l'intervalle viennent de la **plage studentisée** de k moyennes : la
> loi de l'écart entre la plus grande et la plus petite.
> Dunn : z = différence des rangs moyens / √(S²(1/nᵢ + 1/nⱼ)), avec S² la
> variance des rangs, ex æquo compris ; p des deux côtés de la loi normale,
> puis corrigée (Holm, sauf autre `"correction"`).

```
quet g <- {"A": [24.5, 23.5, 26.4, 27.1, 29.9], "B": [28.4, 34.2, 29.5, 32.2, 30.1], "C": [26.1, 28.3, 24.3, 26.2, 27.8]}
quet t <- comparer_deux_a_deux(g)
dist t["paires"]                                         # → [["A", "B"], ["A", "C"], ["B", "C"]]
dist t["differences"]                                    # → [-4.600, -0.2600, 4.340]
dist t["intervalles"]                                    # → [[-8.249, -0.9508], [-3.909, 3.389], [0.6908, 7.989]]
dist [arrondir(p, 3) por cadhuna p in t["p_valeurs"]]    # → [0.014, 0.98, 0.02]
dist comparer_deux_a_deux(g, {"methode": "dunn"})["p_valeurs"]   # → [0.039985, 0.943628, 0.039985]
```

Cet exemple vient de la documentation de SciPy, qui trouve les mêmes
différences, intervalles et valeurs p (0,014, 0,980 et 0,020).

**Limites.** Chaque différence est le premier groupe de la paire moins le
second. Les intervalles sont faits ensemble : à 95 %, tous les intervalles
contiennent la vraie différence dans 95 % des études, pas chacun à part. Le
résultat est exact quand les groupes ont la même taille et la même
dispersion ; avec des tailles inégales, Tukey et Kramer est un peu trop
prudent.. `"dunn"` ne donne pas d'intervalle, et n'est qu'approchée quand un
groupe a moins de 5 valeurs. Le programme `dunn.test` de R donne la moitié
de ces p (un seul côté).

Sources : Tukey, 1949 ; Kramer, 1956 ; Games et Howell, 1976 ; Dunn, 1964 ;
NIST/SEMATECH, 7.4.7.1.

### Corriger des valeurs p

`corriger_p(valeurs)` : plusieurs tests ont donné chacun une valeur p, dans
une liste ou avec un nom (`{"poids": 0.01, "taille": 0.04}`).

| `"methode"` | Limite | Formule, valeurs rangées de la plus petite (i = 1) à la plus grande (n) |
|-------------|--------|-------------------------------------------------------|
| `"holm"` (par défaut) | le risque d'**au moins un** faux positif | (n − i + 1) × p, sans jamais descendre |
| `"bonferroni"` | le même ; toujours plus sévère que Holm | n × p |
| `"hochberg"` | le même, pour des tests indépendants ou liés dans le même sens | (n − i + 1) × p, sans jamais monter vers les petites |
| `"benjamini_hochberg"` | la **part** de faux positifs parmi les tests retenus | n/i × p, de même |
| `"benjamini_yekutieli"` | la même, quel que soit le lien entre les tests | (1 + 1/2 + … + 1/n) × n/i × p, de même |

Une valeur corrigée ne dépasse jamais 1. Elle se compare au seuil choisi
d'avance, comme une valeur p ordinaire.

```
quet p <- {"sommeil": 0.01, "poids": 0.04, "tension": 0.03, "humeur": 0.005, "appétit": 0.2}
quet c <- corriger_p(p)
dist c["tests"]                 # → ["sommeil", "poids", "tension", "humeur", "appétit"]
dist c["p_corrigees"]           # → [0.04, 0.09, 0.09, 0.025, 0.2]
dist corriger_p(p, {"methode": "benjamini_hochberg"})["p_corrigees"]   # → [0.025, 0.05, 0.05, 0.025, 0.2]
```

**Limites.** Fari ne peut corriger que les tests qu'on lui donne : il faut
les compter **tous**, y compris ceux qui n'ont rien donné. Une correction
diminue les faux positifs, mais fait manquer plus de vraies différences.
Faut-il corriger, et sur quels tests ? Les statisticiens n'en sont pas tous
d'accord (Perneger, 1998) ; le décider avant de voir les résultats.

Sources : Holm, 1979 ; Hochberg, 1988 ; Benjamini et Hochberg, 1995 ;
Benjamini et Yekutieli, 2001 ; documentation de `p.adjust` (R).

## Corrélation

`test_correlation(x, y)` : deux mesures prises sur les mêmes sujets
varient-elles ensemble ? r va de −1 à 1 ; 0 veut dire « aucun lien de cette
sorte ». (`correlation` donne seulement le r de Pearson.)

| `"methode"` | r mesure | Valeur p |
|-------------|----------|----------|
| `"pearson"` (par défaut) | un lien en ligne droite | loi de Student |
| `"spearman"` | un lien qui monte ou descend toujours : Pearson sur les rangs | exacte jusqu'à 10 paires, loi de Student au-delà |
| `"kendall"` | la même chose, en comptant les paires de sujets rangées dans le même ordre | exacte jusqu'à 50 paires sans ex æquo, loi normale sinon |

> Formules, avec n paires : t = r √((n − 2)/(1 − r²)), à n − 2 degrés de
> liberté. Intervalle (Fisher) : tanh(atanh r ± z·e), avec e = 1/√(n − 3)
> pour Pearson, √((1 + r²/2)/(n − 3)) pour Spearman (Bonett et Wright,
> 2000) et √(0,437/(n − 4)) pour Kendall (Fieller, Hartley et Pearson, 1957).
> Kendall est le « tau-b », qui tient compte des ex æquo. La p exacte compte
> tous les ordres possibles, et double la plus petite des deux queues.

```
quet clarte <- [44.4, 45.9, 41.9, 53.3, 44.7, 44.1, 50.7, 45.2, 60.1]
quet qualite <- [2.6, 3.1, 2.5, 5.0, 3.6, 4.0, 5.2, 2.8, 3.8]
quet r <- test_correlation(clarte, qualite)
dist [r["r"], r["p_valeur"]]     # → [0.571182, 0.108173]
dist r["intervalle"]             # → [-0.149743, 0.895579]
quet k <- test_correlation(clarte, qualite, {"methode": "kendall"})
dist [k["r"], k["p_valeur"], k["loi"]]   # → [0.444444, 0.119439, "exacte"]
dist test_correlation(clarte, qualite, {"methode": "spearman"})["r"]   # → 0.6
```

Ces données (Hollander et Wolfe, 1973 : neuf lots de thon) sont dans la
documentation de R, qui cherche seulement un lien positif, et trouve pour
Kendall la moitié de ce p : 0,05972.

**Limites.** Un lien n'est pas une cause : une troisième chose peut agir
sur les deux mesures. Un r proche de 0 n'exclut pas un lien en courbe : il
faut regarder le nuage de points. Pearson est sensible à une seule mesure
extrême, et sa valeur p suppose des mesures réparties selon la loi normale.
Une forte corrélation ne dit pas non plus que deux appareils donnent la
même valeur : pour cela, voir la
[concordance](#concordance-de-deux-mesures). Les intervalles de Spearman et
de Kendall sont approchés : dans 320 000 tirages de lois normales, ils
contenaient la vraie valeur 91 à 96 fois sur 100 au lieu de 95 dès 10
paires, mais seulement 75 fois avec 6 paires très liées. Fari le rappelle dans `remarques`
quand il y a moins de 10 paires, ou un r au-delà de 0,8.

Sources : documentation de `cor.test` (R) ; Best et Roberts, 1975 ; Bonett
et Wright, 2000 ; Fieller, Hartley et Pearson, 1957.

## Taille d'un effet

`taille_effet(a, b)` : la différence de deux moyennes, comptée en écarts
types. Une valeur p dépend du nombre de sujets ; la taille d'un effet, non.
Elle sert à comparer des études qui ne mesurent pas dans la même unité, et
à préparer une nouvelle étude.

| Résultat | Différence divisée par |
|----------|------------------------|
| `d` (Cohen) | l'écart type commun des deux groupes ; avec `{"apparie": vrai}`, celui des différences |
| `g` (Hedges) | le même ; corrige d, trop grand en moyenne pour de petits groupes |
| `delta_glass` | l'écart type du **second** groupe (le groupe témoin) |
| `d_moyen`, si apparié | la moyenne des deux écarts types |

> Formules : g = d × Γ(ν/2) / (√(ν/2) Γ((ν − 1)/2)), avec ν degrés de liberté
> (n₁ + n₂ − 2, ou n − 1 si apparié). Les intervalles de d et de g viennent
> de la loi de Student décentrée : les valeurs de d pour lesquelles le t
> observé serait juste au bord.

```
quet film1 <- [9, 7, 8, 9, 8, 9, 9, 10, 9, 9]
quet film2 <- [9, 6, 7, 8, 7, 9, 8, 8, 8, 7]
quet e <- taille_effet(film1, film2)
dist [e["d"], e["intervalle"]]        # → [1.12588, [0.163077, 2.06215]]
dist [e["g"], e["delta_glass"]]       # → [1.07819, 1.05409]
quet memes <- taille_effet(film1, film2, {"apparie": vrai})
dist [memes["d"], memes["d_moyen"]]   # → [1.5, 1.1287]
```

Cet exemple (deux films notés par dix personnes) vient de Lakens (2013),
qui trouve d = 1,13 (0,16 à 2,06), g = 1,08 et, pour les mêmes personnes,
1,50.

**Limites.** Pour des mesures appariées, `d` dépend aussi du lien entre les
deux séries : il ne se compare pas au d de deux groupes ; `d_moyen` s'en
approche mieux. Fari ne traduit pas d en « petit » ou « grand » : les seuils
de Cohen sont des repères arbitraires, et un effet se juge dans son
domaine. L'intervalle suppose des lois normales de même écart type. Pour
plus de deux groupes, voir `eta2` et `omega2` dans
l'[analyse de variance](#analyse-de-variance).

Sources : Lakens, 2013 ; Hedges, 1981 ; documentation du paquet R
effectsize (Fari retrouve ses exemples, à deux décimales).

## Courbe de survie

`kaplan_meier({"temps", "evenements"})` : quelle part des sujets n'a pas
encore eu l'événement étudié (décès, rechute, guérison, panne…), selon la
durée de suivi ? Une ligne par sujet :

- `temps` : durée entre son entrée dans l'étude et l'événement, ou la
  dernière fois qu'on a eu de ses nouvelles ;
- `evenements` : `vrai` (ou 1) si l'événement a eu lieu à ce moment-là ;
  `faux` (ou 0) si le suivi s'est arrêté avant. La durée est alors
  **censurée** : on sait seulement que l'événement n'a pas eu lieu jusque-là.

> Formules (Kaplan et Meier, 1958) : à chaque durée où d sujets ont
> l'événement parmi n encore suivis juste avant, la survie est multipliée
> par (n − d) / n. Variance de Greenwood : S² × Σ d / (n(n − d)).
> Intervalle calculé sur log(−log S), qui reste entre 0 et 1.

```
quet mp <- {"temps": [6, 6, 6, 6, 7, 9, 10, 10, 11, 13, 16, 17, 19, 20, 22, 23, 25, 32, 32, 34, 35], "evenements": [1, 1, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0]}
quet k <- kaplan_meier(mp, {"aux_temps": [10, 20, 40]})
dist [k["sujets"], k["evenements"], k["censures"]]   # → [21, 9, 12]
dist k["temps"]                                  # → [0.0, 6.0, 7.0, 10.0, 13.0, 16.0, 22.0, 23.0]
dist k["a_risque"]                               # → [21, 21, 17, 15, 12, 11, 7, 6]
dist k["survie"]                                 # → [1.0, 0.857143, 0.806723, 0.752941, 0.690196, 0.627451, 0.537815, 0.448179]
dist k["mediane"]                                # → 23.0
dist k["intervalle_mediane"]                     # → [13.0, nul]
dist k["survie_aux_temps"]                       # → [0.752941, 0.627451, nul]
dist k["intervalles_aux_temps"][1]               # → [0.5032, 0.889362]
dist k["indefinis"]                              # → ["borne haute de la médiane indéfinie : l'intervalle de la courbe ne passe pas entièrement sous 50 %", "survie à 40 indéfinie : le dernier suivi s'arrête à 35"]
```

Ce sont les semaines de rémission de 21 enfants d'un essai de Freireich et
al. (1963), un exemple classique des manuels. La **médiane** est la première
durée où la survie descend à 50 % ou moins ; si elle vaut exactement 50 %
jusqu'à l'événement suivant, c'est le milieu des deux. Son intervalle est
celui de Brookmeyer et Crowley (1982). Pour tracer la courbe :
`courbe(k["temps"], k["survie"])` relie les points ; en réalité, la survie
reste plate entre deux points, puis descend d'un coup.

**Limites.** Le calcul suppose que les sujets perdus de vue ont le même
risque que ceux qui restent : c'est faux s'ils partent parce qu'ils vont
moins bien. La fin de la courbe repose sur peu de sujets : lire `a_risque`.
Après le dernier suivi, on ne sait rien, et Fari rend `nul`. Un décès
d'une autre cause n'est pas une censure ordinaire : si un autre événement
empêche celui qu'on étudie, la courbe exagère son risque. Une courbe décrit
un groupe, pas l'avenir d'une personne.

Sources : Kaplan et Meier, 1958 ; Brookmeyer et Crowley, 1982 ; SAS/STAT,
PROC LIFETEST.

## Test du log-rank

`test_logrank(groupes)` : les courbes de survie de plusieurs groupes
diffèrent-elles ? Chaque groupe s'écrit comme pour `kaplan_meier`.

> Formules (Mantel, 1966 ; Peto et al., 1977) : à chaque événement, si tous
> les groupes avaient le même risque, chacun aurait une part des événements
> égale à sa part des sujets encore suivis. `attendus` est la somme de ces
> parts. χ² compare `observes` et `attendus` ; avec deux groupes,
> χ² = (O − E)² / V, où V = Σ d(n − d)·n₁n₂ / (n²(n − 1)).

```
quet mp <- {"temps": [6, 6, 6, 6, 7, 9, 10, 10, 11, 13, 16, 17, 19, 20, 22, 23, 25, 32, 32, 34, 35], "evenements": [1, 1, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0]}
quet autres <- {"temps": [1, 1, 2, 2, 3, 4, 4, 5, 5, 8, 8, 8, 8, 11, 11, 12, 12, 15, 17, 22, 23], "evenements": [1 por cadhuna i in intervalle(1, 22)]}
quet t <- test_logrank({"6-MP": mp, "placebo": autres})
dist [t["observes"], t["attendus"]]              # → [[9, 21], [19.2505, 10.7495]]
dist [t["khi2"], t["ddl"], t["p_valeur"]]        # → [16.7929, 1, 4.16881×10⁻⁵]
quet r <- rapport_risques_instantanes(autres, mp)
dist [r["rapport"], r["intervalle_rapport"]]     # → [4.1786, [1.98121, 8.81312]]
dist [r["rapport_peto"], r["intervalle_peto"]]   # → [5.14618, [2.35068, 11.2662]]
```

La documentation de MedCalc a le même exemple : χ² = 16,7929 et un rapport
de 5,1462 (2,3506 à 11,2663).

**Limites.** Le test est fait pour des risques dont le rapport reste le même
tout au long du suivi. Si les courbes se croisent, il peut ne rien voir. Il
ne dit pas de combien les groupes diffèrent, ni, avec plus de deux groupes,
lequel diffère. p est une approximation, moins sûre avec peu d'événements.
Un groupe que plus personne ne représentait au premier événement ne compte
pas : Fari le dit dans `remarques`.

Sources : Mantel, 1966 ; Peto et al., 1977.

## Rapport des risques instantanés

`rapport_risques_instantanes(premier, second)` (« hazard ratio ») : à un
moment donné, chez les sujets encore suivis, combien de fois l'événement
est-il plus fréquent dans le premier groupe ? L'exemple est ci-dessus.

> Formules, avec O et E observés et attendus du log-rank :
> `rapport` = (O₁/E₁) / (O₂/E₂), intervalle exp(ln rapport ± z·√(1/E₁ + 1/E₂)) ;
> `rapport_peto` = exp((O₁ − E₁)/V), intervalle exp((O₁ − E₁)/V ± z/√V).

Les deux estimations sont proches quand le rapport est voisin de 1. Dans
les simulations de Berry, Kitchin et Mock (1991), la première était la moins
biaisée des deux ; au-delà d'un rapport de 3 (ou sous ⅓), les deux se
trompent, et il faut un [modèle de Cox](#modèle-de-cox). C'est le cas de
cet exemple.

**Limites.** Un seul nombre ne résume bien deux courbes que si le rapport
des risques reste le même pendant tout le suivi. Ce n'est ni un rapport de
durées (un rapport de 2 ne veut pas dire « deux fois moins longtemps »), ni
le risque relatif de
[`comparer_risques`](EPIDEMIOLOGIE.md#comparer-des-risques). Sans événement
dans un groupe, une partie du résultat vaut `nul`, avec la raison.

Sources : Peto et al., 1977 ; Berry, Kitchin et Mock, 1991 ; documentation
de GraphPad Prism (formules et intervalles).

## Combien de sujets ?

Avant une étude, deux questions se répondent l'une par l'autre : combien de
sujets faut-il, et avec tant de sujets, quelle chance a-t-on de voir une
différence qui existe vraiment ? Cette chance est la **puissance**.

| Question | Fonction |
|----------|----------|
| connaître une proportion à une marge près | [`sujets_proportion`](#pour-estimer-une-proportion) |
| comparer deux proportions | [`sujets_deux_proportions`](#pour-comparer-deux-proportions) |
| comparer deux moyennes | [`sujets_deux_moyennes`](#pour-comparer-deux-moyennes) |
| comparer deux survies | [`sujets_deux_survies`](#pour-comparer-deux-survies) |

Les trois fonctions de comparaison ont les mêmes options :

- `puissance` : celle qu'on veut atteindre, 80 % sans autre choix ;
- `alpha` : le risque de conclure à tort à une différence, 5 % ;
- `bilateral` : `vrai` (une différence dans les deux sens compte) ou `faux` ;
  avec `vrai`, la puissance compte aussi la chance, presque toujours
  minuscule, de conclure dans le mauvais sens (R ne le fait qu'avec
  `strict = TRUE`) ;
- `ratio` : sujets du second groupe pour un sujet du premier, 1 ;
- `sujets` : à la place de `puissance` et `ratio`, les effectifs déjà connus
  (`50` par groupe, ou `[60, 40]`) ; Fari rend alors leur puissance.

`sujets` est toujours arrondi à l'entier au-dessus, et `puissance` est
recalculée avec ces effectifs entiers.

**Limites communes.** Le résultat vaut ce que vaut l'hypothèse de départ :
une différence attendue deux fois plus petite demande environ quatre fois
plus de sujets. Prendre la plus petite différence qui compterait vraiment,
pas la plus grande qu'on espère. Le nombre est celui des sujets **analysés** :
pour prévoir 10 % de perdus de vue, diviser par 0.9. Calculer la puissance
après l'étude, avec la différence observée, n'apprend rien de plus que la
valeur p : regarder l'intervalle de confiance.

### Pour estimer une proportion

`sujets_proportion(proportion, marge)` : `proportion` est celle à laquelle
on s'attend ; la marge est en points (15 % à 3 % près : de 12 à 18 %).

> Formule : n = z² · p(1 − p) / marge². Dans une population de N personnes,
> N·n / (N − 1 + n).

```
quet s <- sujets_proportion(15 %, 3 %)
dist s["sujets"]                                 # → 545
dist sujets_proportion(15 %, 3 %, {"population": 2000})["sujets"]   # → 428
dist sujets_proportion(50 %, 5 %, {"niveau": 90 %})["sujets"]       # → 271
dist sujets_proportion(15, 3)                    # → ✦ écrire 15 % ou 0.15
```

Sans aucune idée de la proportion, 50 % donne le plus grand nombre.

**Limites.** Pour un tirage au hasard, simple. Un sondage par familles, par
villages ou par écoles demande plus de sujets. La formule est grossière quand
on attend moins de 5 cas : Fari le dit dans `remarques`.

Sources : Cochran, 1977 (cité par epiR) ; NIST, *Engineering Statistics
Handbook*, 7.2.4.2. Le premier exemple est celui de la documentation d'epiR.

### Pour comparer deux proportions

`sujets_deux_proportions(p1, p2)` : pour un khi-deux
([`test_khi2`](#tableaux-deffectifs)) ; `sujets_fisher` et `puissance_fisher`
sont pour le test exact de Fisher, qui demande un peu plus de sujets.

> Formules, avec d = |p₁ − p₂|, r = n₂/n₁ et p̄ la proportion commune
> (Fleiss) : n₁ = (z_α·√((r + 1)·p̄(1 − p̄)) + z_β·√(r·p₁(1 − p₁) + p₂(1 − p₂)))² / (r·d²).
> Pour Fisher (Casagrande, Pike et Smith, 1978) :
> n₁/4 · (1 + √(1 + 2(r + 1) / (r·n₁·d)))².

```
quet s <- sujets_deux_proportions(50 %, 75 %, {"puissance": 90 %})
dist [s["sujets"], s["total"], s["puissance"]]   # → [[77, 77], 154, 90.11 %]
dist [s["sujets_fisher"], s["puissance_fisher"]] # → [[85, 85], 90.18 %]
dist sujets_deux_proportions(50 %, 75 %, {"sujets": 50})["puissance"]   # → 74.02 %
dist sujets_deux_proportions(10 %, 5 %, {"ratio": 2})["sujets"]         # → [312, 624]
dist sujets_deux_proportions(30 %, 30 %)         # → ✦ différence nulle
```

R donne les mêmes nombres (`power.prop.test` : 76,7 et 0,740).

**Limites.** Formules fondées sur la loi normale. Celle de Fisher est une
approximation : pour 85 sujets par groupe, la puissance exacte de cet
exemple, calculée en parcourant tous les tableaux possibles, est de 90,13 %.

Sources : Fleiss, Tytun et Ury, 1980 ; Casagrande, Pike et Smith, 1978.

### Pour comparer deux moyennes

`sujets_deux_moyennes(difference, ecart_type)` : pour un test de Student. La
différence et l'écart type ont la même sorte d'unité, ou aucune. L'écart type
est celui des mesures dans chaque groupe ; avec `{"apparies": vrai}` (chaque
sujet mesuré deux fois), c'est celui des **différences**, et `sujets` compte
les paires.

> Calcul exact : la statistique t suit une loi de Student décentrée de
> (différence / écart type) · √(n₁n₂ / (n₁ + n₂)). `effet` est la différence
> divisée par l'écart type.

```
quet s <- sujets_deux_moyennes(5 mmHg, 12 mmHg)
dist [s["sujets"], s["puissance"], s["effet"]]   # → [[92, 92], 80.26 %, 0.416667]
dist sujets_deux_moyennes(5 mmHg, 12 mmHg, {"sujets": [60, 40]})["puissance"]   # → 52.45 %
dist sujets_deux_moyennes(5 mmHg, 12 mmHg, {"apparies": vrai})["sujets"]        # → 48
dist sujets_deux_moyennes(1, 1, {"puissance": 90 %})["sujets"]                  # → [23, 23]
dist sujets_deux_moyennes(5 mmHg, 12)            # → ✦ n'en a pas
```

Le dernier nombre est celui de `power.t.test` dans R (22,02).

**Limites.** Mesures à peu près normales, même écart type dans les deux
groupes. L'écart type vient souvent d'une petite étude, qui le connaît mal.

Source : R, documentation et code de `power.t.test`.

### Pour comparer deux survies

`sujets_deux_survies(survie1, survie2)` : la part de chaque groupe qui
n'aura pas encore eu l'événement à la fin de l'étude. Pour un
[test du log-rank](#test-du-log-rank), c'est le nombre d'**événements** qui
compte ; `evenements` le donne, et `sujets` en découle.

> Formules : rapport des risques instantanés R = ln S₁ / ln S₂ ; avec π₁ et
> π₂ les parts des deux groupes, événements = (z_α + z_β)² / (π₁π₂·(ln R)²)
> (Schoenfeld, 1981 et 1983). Avec `{"methode": "freedman"}` :
> (z_α + z_β)²·(1 + kR)² / (k(1 − R)²), k = n₁/n₂ (Freedman, 1982).

```
quet s <- sujets_deux_survies(45 %, 30 %, {"puissance": 90 %})
dist [s["evenements"], s["sujets"], s["rapport"]]   # → [250, [200, 200], 0.663227]
dist sujets_deux_survies(45 %, 30 %, {"sujets": 100})["puissance"]   # → 63.14 %
quet f <- sujets_deux_survies(62.93 %, 51.10 %, {"rapport": 0.7, "methode": "freedman"})
dist f["sujets"]                                 # → [294, 294]
```

Le premier exemple est celui de Therneau et Grambsch, repris par epiR ; le
dernier, de Rosner, repris par powerSurvEpi. `rapport` impose un rapport des
risques au lieu de le déduire des deux survies. Avec `sujets`, `evenements`
est le nombre moyen d'événements attendus.

**Limites.** Suppose un rapport des risques constant pendant tout le suivi.
Si les sujets n'entrent pas tous en même temps, ou sont perdus de vue, la
part d'événements à la fin est plus faible : donner des survies qui en
tiennent compte. Les deux formules s'écartent quand le rapport est loin de 1
ou que les groupes sont très inégaux.

Sources : Schoenfeld, 1981 et 1983 ; Freedman, 1982.

## Synthèse d'études

`meta_analyse(etudes)` : réunir plusieurs études sur la même question en un
seul effet moyen. Trois façons de donner les études :

| Ce qu'on a | À écrire |
|------------|----------|
| des effectifs | `{"Étude A": [[cas, non-cas], [cas, non-cas]], …}`, exposés (ou traités) d'abord ; `mesure` : `"rapport_cotes"` (par défaut), `"risque_relatif"` ou `"difference_risques"` |
| des différences, avec ou sans unité | `{"effets": […], "erreurs_types": […]}` ou `{"effets": […], "intervalles": [[b, h], …]}` |
| des rapports (de cotes, de risques…) | `{"rapports": […], "intervalles": [[b, h], …]}` ou `{"rapports": […], "erreurs_types": […]}`, erreurs-types des **logarithmes** |

> Formules (DerSimonian et Laird, 1986), avec yᵢ l'effet de l'étude i, sᵢ son
> erreur-type et wᵢ = 1/sᵢ² : effet fixe ȳ = Σwᵢyᵢ / Σwᵢ ;
> Q = Σwᵢ(yᵢ − ȳ)² ; τ² = (Q − (k − 1)) / (Σwᵢ − Σwᵢ²/Σwᵢ), ou 0 si c'est
> négatif ; effet aléatoire : même moyenne, avec les poids 1/(sᵢ² + τ²).
> I² = (Q − (k − 1)) / Q (Higgins et Thompson, 2002). Les rapports sont
> calculés sur leurs logarithmes, puis remis en rapports.

```
quet essais <- [[[5, 151], [8, 66]], [[5, 298], [17, 286]], [[12, 553], [9, 468]], [[69, 1501], [94, 1471]], [[9, 94], [11, 94]], [[313, 4346], [352, 4298]]]
quet m <- meta_analyse(essais)
dist [m["effet"], m["intervalle"]]               # → [0.723253, [0.534811, 0.978091]]
dist m["poids"]                                  # → [5.918 %, 7.420 %, 9.398 %, 29.48 %, 8.554 %, 39.23 %]
dist [m["i2"], m["tau"], m["p_heterogeneite"]]   # → [48.34 %, 0.232306, 0.0848946]
dist m["prediction"]                             # → [0.33359, 1.56808]
dist [m["effet_fixe"], m["intervalle_fixe"]]     # → [0.820906, [0.716551, 0.940459]]
```

Ces six essais sont l'exemple de DerSimonian et Kacker (2007), qui trouvent
−0,3240 pour le logarithme de l'effet, 0,1540 pour son erreur-type et
0,2323 pour τ : les mêmes nombres.

- `effet` suppose que le véritable effet **varie** d'une étude à l'autre
  (autres lieux, autres personnes) : c'est la moyenne de ces effets, et
  `tau` leur écart type.
- `effet_fixe` suppose que toutes les études mesurent **le même** effet. Les
  grandes études y comptent plus : ici, la dernière pèse 74 %, au lieu de
  39 %.
- `i2` est la part de la dispersion que le hasard n'explique pas ;
  `prediction` dit où tomberait l'effet d'une étude de plus (Higgins et al.,
  2009). Il est bien plus large que l'intervalle de la moyenne : ici, il
  contient 1.

```
quet publies <- {"rapports": [0.72, 0.95, 0.60, 0.81], "intervalles": [[0.51, 1.02], [0.70, 1.29], [0.38, 0.95], [0.66, 0.99]]}
quet m <- meta_analyse(publies)
dist [m["effet"], m["intervalle"], m["i2"]]      # → [0.797484, [0.687938, 0.924474], 3.148 %]
dist meta_analyse({"A": [[5, 10], [0, 12]], "B": [[5, 10], [3, 12]]})   # → ✦ case à zéro
```

Les intervalles des études sont lus comme des intervalles à 95 % ; sinon,
écrire `{"niveau_etudes": 0.9}`. Un effet loin du milieu de son intervalle
est signalé dans `remarques` : c'est souvent une faute de copie.

**Limites.** Une moyenne ne vaut pas mieux que les études qu'elle réunit, ni
que la façon de les choisir : les études sans résultat net sont moins
souvent publiées ([`biais_publication`](#biais-de-publication) en cherche des
traces). Avec peu d'études, τ est mal
connu et l'intervalle est trop étroit. Le test d'hétérogénéité voit mal les
différences quand les études sont peu nombreuses. I² ne dit pas si les
effets diffèrent beaucoup : `tau` et `prediction` le disent. Une étude avec
une case à zéro est refusée : Fari n'ajoute pas ½ en silence ;
[`mantel_haenszel`](EPIDEMIOLOGIE.md#mantel-et-haenszel) l'accepte.

Sources : DerSimonian et Laird, 1986 ; DerSimonian et Kacker, 2007 ; Higgins
et Thompson, 2002 ; Higgins, Thompson et Spiegelhalter, 2009 ;
documentation du paquet R metafor.

## Biais de publication

`biais_publication(etudes)` : une petite étude sans résultat net reste souvent
dans un tiroir. Les petites études **publiées** montrent alors de plus grands
effets que les grandes, et leur moyenne est exagérée. Cette fonction prend les
mêmes données que [`meta_analyse`](#synthèse-détudes) et cherche ce décalage.

| Résultat | Ce que c'est |
|----------|--------------|
| `egger` | l'effet change-t-il avec l'erreur-type ? `biais` vaut 0 si l'entonnoir est symétrique ; `effet_limite` est l'effet qu'aurait une étude immense |
| `begg` | la même question avec des rangs : tau de Kendall |
| `complement` | combien d'études il faudrait ajouter pour que l'entonnoir soit symétrique, de quel `cote`, et l'effet moyen avec elles |

> Formules : Egger et al. (1997), droite de yᵢ/sᵢ selon 1/sᵢ, dont l'ordonnée à
> l'origine est `biais` ; loi de Student à k − 2 degrés de liberté. Begg et
> Mazumdar (1994) : tau entre (yᵢ − ȳ)/√(sᵢ² − 1/Σwⱼ) et sᵢ². Duval et Tweedie
> (2000) : estimateur L₀, avec l'effet moyen de `meta_analyse`, recommencé
> jusqu'à ce que le nombre ne change plus. Les rapports sont pris en
> logarithmes.

```
quet tabac <- {"rapports": [1.18, 1.45, 2.02, 1.20, 0.75, 2.07, 2.13, 0.80, 0.79, 2.01, 1.23, 1.20, 1.52, 1.03, 1.55, 1.03, 2.34, 1.65, 1.19, 1.52, 2.16, 1.08, 2.55, 1.62, 1.06, 0.79, 0.74, 2.27, 0.97, 1.60, 1.19, 1.66, 1.26, 1.10, 1.66, 1.16, 1.11], "intervalles": [[0.90, 1.54], [1.02, 2.08], [0.48, 8.56], [0.80, 1.60], [0.43, 1.30], [0.81, 5.25], [1.19, 3.83], [0.34, 1.90], [0.25, 2.45], [1.09, 3.72], [0.81, 1.87], [0.50, 3.30], [0.87, 2.63], [0.41, 2.55], [0.90, 2.67], [0.61, 1.74], [0.81, 6.75], [1.16, 2.35], [0.82, 1.73], [0.39, 5.96], [1.08, 4.29], [0.64, 1.82], [0.74, 8.78], [0.90, 2.91], [0.74, 1.52], [0.62, 1.02], [0.32, 1.69], [0.75, 6.82], [0.78, 1.21], [0.80, 3.00], [0.66, 2.13], [0.73, 3.78], [1.04, 1.54], [0.62, 1.96], [1.12, 2.45], [0.80, 1.69], [0.67, 1.84]]}
quet b <- biais_publication(tabac)
dist [b["effet"], b["intervalle"]]                               # → [1.23849, [1.12922, 1.35832]]
dist [b["egger"]["biais"], b["egger"]["p_valeur"]]               # → [0.901933, 0.0227642]
dist [b["begg"]["tau"], b["begg"]["p_valeur"]]                   # → [0.144144, 0.215688]
quet c <- b["complement"]
dist [c["manquantes"], c["cote"], c["effet"], c["intervalle"]]   # → [7, "gauche", 1.18996, [1.08163, 1.30915]]
dist biais_publication({"effets": [1, 2], "erreurs_types": [1, 2]})   # → ✦ au moins 3 études
```

Ce sont les 37 études réunies par Hackshaw (1998) sur le cancer du poumon et
la fumée des autres. Il en manquerait 7 à gauche, de petites études sans effet
visible ; avec elles, le rapport passerait de 1,24 à 1,19. Le test d'Egger voit
un décalage, celui de Begg non : cela arrive souvent, le second est le moins
sensible.

Options : `mesure`, `niveau`, `niveau_etudes` comme `meta_analyse` ; `modele`
(`"aleatoire"` ou `"fixe"`), l'effet moyen du complément ; `cote` (`"gauche"` ou
`"droite"`), où chercher les études absentes — sinon, du côté que la pente
désigne. Dessiner : [`tracer_entonnoir`](#tracer-un-entonnoir).

**Limites.** Un entonnoir de travers **ne prouve pas** que des études ont été
cachées. Le manuel Cochrane donne d'autres raisons : des petites études moins
bien faites, un effet vraiment différent chez les gens qu'elles suivent, un
effet et une erreur-type liés par le calcul (rapports de cotes), ou le hasard.
Il demande au moins 10 études, de tailles différentes, et rappelle que ces
tests voient mal : ne rien trouver ne veut pas dire qu'il ne manque rien. Les
études ajoutées sont **imaginaires** : `complement` montre à quel point la
moyenne est fragile, il ne donne pas la vraie valeur.

Sources : Egger et al., 1997 ; Begg et Mazumdar, 1994 ; Duval et Tweedie,
2000 ; Sterne et al., 2011 ; manuel Cochrane, chapitre 13 ; Hackshaw, 1998
(données du paquet R metadat) ; paquet R metafor.

## Régression à plusieurs facteurs

`regression_multiple({"valeurs", "facteurs"})` : une **mesure** (une tension,
un poids) selon plusieurs facteurs à la fois. L'effet d'un facteur est alors
calculé à valeurs égales des autres. Les facteurs s'écrivent comme pour
[`regression_logistique`](#régression-logistique). Pour un seul facteur et une
courbe, voir `ajuster` dans [`DONNEES.md`](DONNEES.md).

> Modèle : y = b₀ + b₁x₁ + b₂x₂ + … Les coefficients rendent la plus petite
> possible la somme des carrés des résidus (moindres carrés). Intervalles et
> valeurs p : loi de Student à n − k − 1 degrés de liberté, pour n sujets et
> k facteurs ; modèle entier : loi de Fisher.

```
quet ages <- [34 a, 41 a, 45 a, 48 a, 50 a, 52 a, 55 a, 57 a, 60 a, 62 a, 65 a, 68 a]
quet fume <- [faux, vrai, faux, faux, vrai, faux, vrai, faux, vrai, faux, vrai, faux]
quet tension <- [118 mmHg, 127 mmHg, 121 mmHg, 125 mmHg, 131 mmHg, 124 mmHg, 135 mmHg, 129 mmHg, 138 mmHg, 131 mmHg, 142 mmHg, 133 mmHg]
quet m <- regression_multiple({"valeurs": tension, "facteurs": {"âge": ages, "fumeur": fume}})
dist m["coefficients"]                           # → {constante: 98.7942 mmHg, âge: 0.517597 mmHg/a, fumeur: 7.75203 mmHg}
dist m["intervalles"]["fumeur"]                  # → [5.97279 mmHg, 9.53127 mmHg]
dist m["p_valeurs"]["fumeur"]                    # → 4.03663×10⁻⁶
dist [m["r2"], m["r2_ajuste"], m["ecart_residuel"]]   # → [0.970048, 0.963392, 1.337 mmHg]
dist [m["f"], m["ddl"], m["p_valeur"]]           # → [145.741, [2, 9], 1.39287×10⁻⁷]
dist m["inflation"]                              # → {âge: 1.00961, fumeur: 1.00961}
dist [m["calculees"][1], m["residus"][1], m["influences"][1]]   # → [116.4 mmHg, 1.607 mmHg, 0.690144]
```

- L'effet d'une mesure est celui d'**une unité** de plus, dans l'unité de la
  mesure par unité du facteur. La constante est la valeur quand tous
  les facteurs valent zéro ; elle n'a souvent pas de sens concret.
- `r2` est la part des écarts entre sujets que le modèle reproduit.
  Elle monte toujours quand on ajoute un facteur, même inutile ; `r2_ajuste`
  en tient compte.
- `inflation` dit par combien les autres facteurs multiplient la variance de
  chaque coefficient (1 : aucun lien entre eux). Deux facteurs qui disent
  presque la même chose se partagent mal l'effet.
- `influences` est la distance de Cook de chaque sujet : combien les
  coefficients bougeraient sans lui. Un sujet qui se détache mérite qu'on
  relise sa mesure, pas qu'on l'enlève.

**Limites.** Le modèle suppose des effets en ligne droite, qui s'ajoutent, et
des résidus de même taille partout, sans lien entre eux ; tracer les
`residus` contre les `calculees` aide à le voir. Un effet « à valeurs égales
des autres » ne corrige que les facteurs donnés, et ne prouve pas une cause.
Il ne vaut pas en dehors des valeurs observées. Fari ne choisit pas les
facteurs et ne trace pas de limite entre une bonne et une mauvaise valeur.

Sources : NIST, *Statistical Reference Datasets*, jeu de Longley (résultats
certifiés, retrouvés par les tests de Fari) ; Longley, 1967 ; statsmodels.

## Régression logistique

`regression_logistique({"issues", "facteurs"})` : une issue, oui ou non,
selon **plusieurs** facteurs à la fois. Le rapport de cotes d'un facteur est
alors calculé à valeurs égales des autres.

> Modèle : ln(p / (1 − p)) = b₀ + b₁x₁ + b₂x₂ + … Les coefficients rendent
> les données les plus vraisemblables (maximum de vraisemblance, par la
> méthode de Newton). Rapport de cotes d'un facteur : eᵇ ; intervalle :
> e^(b ± z·s) ; valeurs p de Wald, par b / s.

```
quet ages <- [34, 41, 45, 48, 50, 52, 55, 57, 60, 62, 65, 68, 70, 73, 38, 44, 59, 66]
quet fume <- [0, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0, 0, 1]
quet malade <- [0, 0, 0, 0, 1, 1, 0, 1, 0, 1, 1, 1, 1, 0, 0, 0, 1, 0]
quet m <- regression_logistique({"issues": malade, "facteurs": {"âge": [x * (1 a) por cadhuna x in ages], "fumeur": fume}})
dist m["coefficients"]                           # → {constante: -5.6925, âge: 0.0882802 a⁻¹, fumeur: 1.23019}
dist m["rapports_cotes"]                         # → {âge: 1.09229, fumeur: 3.42187}
dist m["intervalles"]                            # → {âge: [0.981521, 1.21557], fumeur: [0.391922, 29.8763]}
dist m["p_valeurs"]["fumeur"]                    # → 0.26583
dist [m["khi2"], m["ddl"], m["p_valeur"]]        # → [5.08789, 2, 0.078556]
```

- Un facteur est une liste de mesures, ou de `vrai` et `faux` (1 et 0), dans
  l'ordre des sujets. Pour des catégories, écrire un facteur vrai ou faux
  par catégorie, sauf une, à laquelle les autres sont comparées.
- Le rapport de cotes d'une mesure est celui d'**une unité** de plus : ici,
  1,09 par an, soit 1,09¹⁰ ≈ 2,4 pour dix ans.
- Si le facteur est compté dans une unité immense devant ses valeurs (des
  grammes pour des nanogrammes), son rapport peut dépasser ce qu'un nombre
  peut écrire : il vaut alors `nul`, et `indefinis` dit pourquoi.
- `khi2`, `ddl` et `p_valeur` comparent le modèle entier à un modèle sans
  aucun facteur (rapport des vraisemblances).
- `probabilites` est la probabilité calculée pour chaque sujet de l'étude ;
  [`courbe_roc`](#courbe-roc) peut la juger.

Avec un seul facteur oui ou non, on retrouve le rapport de cotes de
[`comparer_risques`](EPIDEMIOLOGIE.md#comparer-des-risques) et son
intervalle.

**Limites.** Il faut assez d'événements pour chaque facteur : avec moins
d'une dizaine, les coefficients et leurs intervalles sont peu fiables
(Peduzzi et al., 1996) ; les 8 malades de l'exemple ne suffisent pas pour
deux facteurs. Le modèle suppose que chaque unité de plus a le même effet, et
qu'un facteur n'en change pas un autre. Il ne corrige que les facteurs
qu'on lui donne, et ne prouve pas une cause. Un rapport de cotes n'est pas
un risque relatif quand l'événement est fréquent. Si un facteur sépare
parfaitement les malades des autres, le coefficient serait infini : c'est
une erreur, dite clairement. Les probabilités décrivent les sujets de
l'étude ; ce ne sont pas des prévisions pour une personne.

Sources : Cox, 1958 ; documentation de SAS/STAT, PROC LOGISTIC (existence
d'une solution) ; statsmodels (exemple de Spector et Mazzeo) ; Peduzzi et
al., 1996.

## Régression de Poisson

`regression_poisson({"cas", "exposition", "facteurs"})` : un **nombre de cas**
selon plusieurs facteurs, une ligne par groupe. `exposition` est la
durée totale de suivi, ou la population, de chaque ligne ; sans elle, toutes
les lignes comptent autant. Avec un seul facteur oui ou non et deux lignes, on
retrouve [`comparer_taux`](EPIDEMIOLOGIE.md#comparer-des-taux).

> Modèle : ln(cas attendus / exposition) = b₀ + b₁x₁ + b₂x₂ + …, et les cas
> suivent la loi de Poisson. Rapport de taux d'un facteur : eᵇ ;
> intervalle : e^(b ± z·s). Déviance : 2 Σ [y ln(y/m) − (y − m)] ; χ² de
> Pearson : Σ (y − m)²/m, pour y cas observés et m attendus.

```
quet morts <- [32, 104, 206, 186, 102, 2, 12, 28, 28, 31]
quet suivi <- [n * (1 a) por cadhuna n in [52407, 43248, 28612, 12663, 5317, 18790, 10673, 5710, 2585, 1462]]
quet tranche <- [1, 2, 3, 4, 5, 1, 2, 3, 4, 5]
quet facteurs <- {"fumeur": [i <= 5 por cadhuna i in intervalle(1, 11)], "45-54": [t = 2 por cadhuna t in tranche], "55-64": [t = 3 por cadhuna t in tranche], "65-74": [t = 4 por cadhuna t in tranche], "75-84": [t = 5 por cadhuna t in tranche]}
quet m <- regression_poisson({"cas": morts, "exposition": suivi, "facteurs": facteurs})
dist m["rapports_taux"]                          # → {fumeur: 1.42552, 45-54: 4.41058, 55-64: 13.8392, 65-74: 28.5168, 75-84: 40.4512}
dist m["intervalles"]["fumeur"]                  # → [1.15498, 1.75942]
dist m["taux_base"]                              # → 0.000363647 a⁻¹
dist [m["khi2"], m["ddl"]]                       # → [922.935, 5]
dist [m["deviance"], m["ddl_reste"], m["p_deviance"]]   # → [12.1324, 4, 0.0163936]
dist [m["khi2_pearson"], m["dispersion"]]        # → [11.1553, 2.78883]
quet large <- regression_poisson({"cas": morts, "exposition": suivi, "facteurs": facteurs}, {"dispersion": "estimee"})
dist large["intervalles"]["fumeur"]              # → [0.86648, 2.34524]
```

Ce sont les morts par maladie coronaire des médecins britanniques suivis par
Doll et Hill, dans l'exemple du manuel de Stata, qui donne les mêmes nombres.

- `p_deviance` et `p_pearson` demandent si les écarts entre `attendus` et
  cas observés sont de la taille que le hasard donnerait. Ici ils sont plus
  grands : l'effet du tabac n'est pas le même à tous les âges, ce que ce
  modèle ne sait pas dire.
- `dispersion` est le χ² de Pearson divisé par `ddl_reste` : proche de 1 si la
  loi de Poisson convient. Quand les cas varient davantage (ils arrivent par
  grappes, ou un facteur manque), les intervalles sont trop étroits ;
  `{"dispersion": "estimee"}` élargit les erreurs-types par √dispersion.

**Limites.** Chaque cas doit être indépendant des autres. Avec moins de 5 cas
attendus dans une ligne, `p_deviance` et `p_pearson` sont approximatives : une
remarque le dit. Une catégorie sans aucun cas donnerait un coefficient
infini : c'est une erreur. Le modèle décrit des groupes, pas une personne, et
ne prouve pas une cause.

Sources : Frome et Checkoway, 1985 ; manuel de Stata, [R] poisson (données de
Doll et Hill, 1966) ; statsmodels.

## Modèle de Cox

`modele_cox({"temps", "evenements", "facteurs"})` : la même idée pour des
durées de suivi. Les temps et les événements s'écrivent comme pour
[`kaplan_meier`](#courbe-de-survie), les facteurs comme pour
[`regression_logistique`](#régression-logistique).

> Modèle (Cox, 1972) : le risque instantané est h₀(t)·e^(b₁x₁ + b₂x₂ + …), où
> h₀, le risque de base, peut avoir n'importe quelle forme. À chaque
> événement, on compare le sujet touché à tous ceux encore suivis ; les
> coefficients rendent ces comparaisons les plus vraisemblables. Événements
> à la même date : Efron (1977), comme R, ou `{"egalites": "breslow"}`
> (Breslow, 1974).

```
quet temps <- [6, 6, 6, 6, 7, 9, 10, 10, 11, 13, 16, 17, 19, 20, 22, 23, 25, 32, 32, 34, 35, 1, 1, 2, 2, 3, 4, 4, 5, 5, 8, 8, 8, 8, 11, 11, 12, 12, 15, 17, 22, 23]
quet rechute <- [1, 1, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0] + [1 por cadhuna i in intervalle(21)]
quet placebo <- [i >= 21 por cadhuna i in intervalle(42)]
quet globules <- [2.31, 4.06, 3.28, 3.20, 4.43, 2.80, 2.96, 2.70, 2.60, 2.88, 3.60, 2.16, 2.05, 2.01, 2.32, 2.57, 1.78, 2.20, 2.53, 1.47, 1.45, 2.80, 5.00, 4.91, 4.48, 4.01, 4.36, 2.42, 3.49, 3.97, 3.52, 3.05, 2.32, 3.26, 3.49, 2.12, 1.50, 3.06, 2.30, 2.95, 2.73, 1.97]
quet seul <- modele_cox({"temps": temps, "evenements": rechute, "facteurs": {"placebo": placebo}})
dist [seul["rapports_risques"], seul["intervalles"]]   # → [{placebo: 4.81687}, {placebo: [2.14651, 10.8093]}]
quet deux <- modele_cox({"temps": temps, "evenements": rechute, "facteurs": {"placebo": placebo, "globules": globules}})
dist deux["rapports_risques"]                    # → {placebo: 3.99912, globules: 5.42431}
dist [deux["khi2"], deux["ddl"], deux["p_valeur"]]   # → [46.7123, 2, 7.18695×10⁻¹¹]
```

Ce sont les 42 enfants de la [courbe de survie](#courbe-de-survie), avec le
logarithme de leurs globules blancs (données du manuel de Kleinbaum et
Klein). R donne les mêmes nombres : 4,817 (2,147 à 10,81), puis 3,999 et
5,424. À globules égaux, le rapport passe de 4,8 à 4,0 : une partie de
l'écart entre les deux groupes venait des globules.

`rapports_risques` est un rapport de risques **instantanés**, pour une unité
de plus du facteur. `khi2` compare le modèle entier à un modèle sans
facteur.

**Limites.** Le rapport des risques doit rester le même pendant tout le
suivi : si deux courbes de `kaplan_meier` se croisent, le modèle ne convient
pas. [`verifier_cox`](#vérifier-un-modèle-de-cox) le teste. Les facteurs sont ceux du début du suivi. Pour
le reste, mêmes limites que la régression logistique : assez d'événements
par facteur (Peduzzi et al., 1995), pas de preuve d'une cause, et une erreur
claire si un coefficient serait infini. Le modèle ne donne pas la durée de
vie d'une personne.

Sources : Cox, 1972 ; Efron, 1977 ; Breslow, 1974 ; Peduzzi et al., 1995 ;
Therneau, « validate » du paquet R survival (exemples calculés à la main) ;
université de Virginie, *Statistical Modeling Examples in R*.

### Vérifier un modèle de Cox

`verifier_cox({"temps", "evenements", "facteurs"})` : les mêmes données que
`modele_cox`. L'effet de chaque facteur est-il resté le même pendant tout le
suivi, comme le modèle le suppose ?

> À chaque événement, on compare les facteurs du sujet touché à la moyenne
> de ceux encore suivis, pondérée par leur risque : c'est le résidu de
> Schoenfeld (1982). Si l'effet ne change pas, ces résidus n'ont pas de
> tendance. Le test (Grambsch et Therneau, 1994) est le test du score pour un
> effet b + c·g(t), avec c = 0 ; il suit un χ² à un degré de liberté par
> facteur. Calcul exact, comme `cox.zph` de R depuis la version 3 de survival.

```
quet temps <- [1, 2, 3, 4, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18, 20, 21, 23, 24, 26, 27]
quet panne <- [1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1]
quet usine <- [1, 1, 1, 1, 0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 1, 1]
quet donnees <- {"temps": temps, "evenements": panne, "facteurs": {"usine": usine}}
dist modele_cox(donnees)["rapports_risques"]     # → {usine: 0.906407}
quet v <- verifier_cox(donnees)
dist [v["khi2"]["usine"], v["p_valeurs"]["usine"]]   # → [5.48429, 0.0191881]
dist [v["effets"]["usine"][1], v["effets"]["usine"][longueur(v["effets"]["usine"])]]   # → [1.87764, -0.0982668]
dist v["concordance"]                            # → 0.447368
```

Un seul rapport, 0,91, laisserait croire que l'usine ne change presque rien.
En fait, son coefficient est de 1,9 au premier événement puis baisse : au
début, les machines de cette usine tombent en panne plus tôt ; plus tard, non.
Ces données ont été inventées pour montrer ce cas.

- `p_valeurs` : un test par facteur ; `p_ensemble` : tous à la fois. Une
  petite valeur p dit que l'effet change avec le temps ; une grande ne
  prouve pas qu'il est constant, surtout avec peu d'événements.
- `effets` est le coefficient vu à chaque événement, et `temps` sa date :
  les tracer (`nuage(v["temps"], v["effets"]["usine"])`) montre **comment**
  l'effet change, ce qu'aucune valeur p ne dit.
- `concordance` (Harrell) : parmi les paires de sujets qu'on peut comparer,
  la part où le plus exposé selon le modèle est touché le premier. 0,5 :
  comme au hasard ; 1 : toujours.

| Option | Effet |
|--------|-------|
| `echelle` | g(t) : `"survie"` (par défaut, 1 − la survie de Kaplan-Meier juste avant), `"rang"` (parmi toutes les durées de suivi), `"temps"` ou `"log"` |
| `egalites` | comme dans `modele_cox` : `"efron"` (par défaut) ou `"breslow"` |

**Si l'effet change**, un seul rapport de risques résume mal l'étude. On
peut couper le suivi en périodes et faire un modèle pour chacune, ou décrire
les courbes. Le test ne voit que les changements qui suivent `echelle` ;
un effet qui monte puis redescend peut lui échapper.

Sources : Schoenfeld, 1982 ; Grambsch et Therneau, 1994 ; Therneau, vignettes
et aide du paquet R survival, et ses résultats pour le jeu `ovarian`.

## Risques concurrents

Quand plusieurs choses peuvent arriver et que la première empêche les autres
(mourir du cœur empêche de mourir d'un cancer), la survie de
[`kaplan_meier`](#courbe-de-survie) ne convient pas à une seule cause : elle
traite les autres comme des suivis arrêtés, comme si ces sujets pouvaient
encore être touchés, et surestime la probabilité (Austin et al., 2016).

### Incidence cumulée

`incidence_cumulee({"temps", "causes"})` : la probabilité, au fil du temps,
d'avoir été touché par chaque cause. Une cause est un texte ou un entier à
partir de 1 ; `faux` ou 0 dit que le suivi s'est arrêté avant.

> À chaque date t : F(t) = F(avant) + S(avant)·d/n, où d est le nombre de
> sujets touchés par la cause, n celui des sujets encore suivis, et S la part
> de ceux à qui rien n'est arrivé (Aalen, 1978, avec sa variance) ;
> intervalle : F^exp(± z·s / (F·ln F)), qui reste entre 0 et 1.

```
quet temps <- [2 a, 3 a, 3 a, 5 a, 6 a, 6 a, 7 a, 8 a, 9 a, 10 a, 12 a, 12 a]
quet causes <- ["cœur", "autre", "cœur", faux, "cœur", "autre", faux, "cœur", "autre", "cœur", faux, "autre"]
quet i <- incidence_cumulee({"temps": temps, "causes": causes}, {"aux_temps": [6 a, 10 a]})
dist i["evenements"]                             # → {cœur: 5, autre: 4}
dist i["incidences"]["cœur"]                     # → [0.0, 0.0833333, 0.166667, 0.260417, 0.372917, 0.372917, 0.485417, 0.485417]
dist i["incidences_aux_temps"]                   # → {cœur: [0.260417, 0.485417], autre: [0.177083, 0.289583]}
dist i["intervalles_aux_temps"]["cœur"][2]       # → [0.142593, 0.764765]
quet k <- kaplan_meier({"temps": temps, "evenements": [c = "cœur" por cadhuna c in causes]}, {"aux_temps": 10 a})
dist 1 - k["survie_aux_temps"][1]                # → 0.611111
```

La dernière ligne traite l'autre cause comme un suivi arrêté : elle donne
trop.

- À chaque date, les incidences de toutes les causes et `survie` (rien
  n'est arrivé) font 1.
- `aux_temps` donne `incidences_aux_temps` et `intervalles_aux_temps`. Après
  le dernier suivi, on ne sait rien : `nul`, avec la raison.
- `bornes_basses` et `bornes_hautes` valent `nul` tant qu'une cause n'est pas
  survenue.

### Test de Gray

`test_gray({"A": données, "B": données, …})` : l'incidence cumulée de chaque
cause est-elle la même dans tous les groupes ? Un test par cause.

> Comme le [log-rank](#test-du-log-rank), mais un sujet déjà touché par une
> autre cause compte encore parmi ceux « à risque », pour la part qui serait
> toujours suivie : le test compare les courbes d'incidence cumulée
> elles-mêmes (Gray, 1988).

```
quet ici <- {"temps": [2, 3, 3, 5, 6, 6, 7, 8, 9, 10], "causes": [1, 2, 1, 0, 1, 2, 0, 1, 2, 1]}
quet la_bas <- {"temps": [1, 4, 4, 5, 7, 8, 8, 10, 11, 12], "causes": [2, 2, 1, 0, 2, 1, 2, 0, 2, 1]}
quet g <- test_gray({"ici": ici, "là-bas": la_bas})
dist g["evenements"]                             # → {1: [5, 3], 2: [3, 5]}
dist [g["khi2"], g["ddl"]]                       # → [{1: 2.43601, 2: 0.157242}, {1: 1, 2: 1}]
dist g["p_valeurs"]                              # → {1: 0.118577, 2: 0.691708}
```

**Deux questions différentes.** Le test de Gray compare ce qui **arrive**
dans chaque groupe, autres causes comprises. Pour savoir si un facteur agit
sur une cause elle-même, faire un [`modele_cox`](#modèle-de-cox) où les
autres causes sont des suivis arrêtés (`"evenements": [c = "cœur" por cadhuna
c in causes]`) : c'est le risque instantané propre à cette cause. Les deux
réponses peuvent être opposées : un traitement qui évite une cause laisse
plus de temps aux autres. Regarder toutes les causes, pas une seule.

**Limites.** Un suivi arrêté ne doit avoir aucun lien avec ce qui serait
arrivé ensuite. Avec peu d'événements, les intervalles sont larges et le test
de Gray voit mal les écarts. Fari n'a pas la régression de Fine et Gray.
L'incidence cumulée décrit un groupe suivi, pas une personne.

Sources : Aalen, 1978 ; Gray, 1988 ; Putter et al., 2007 ; Austin
et al., 2016 ; Coviello et Boggess, 2004 ; paquet R cmprsk (les tests de Fari
retrouvent ses résultats).

## Figures

Cinq figures toutes faites. Elles prennent **les mêmes données** que la
fonction de calcul qui porte le même sujet, l'appellent, et dessinent ses
nombres : la figure et le calcul ne peuvent pas se contredire.

| Figure | Données de | Ce qu'on voit |
|--------|------------|---------------|
| `tracer_survie` | [`kaplan_meier`](#courbe-de-survie) | l'escalier de survie, et combien de sujets sont encore suivis |
| `tracer_roc` | [`courbe_roc`](#courbe-roc) | la courbe, la diagonale du hasard, l'aire |
| `tracer_concordance` | [`concordance`](#concordance-de-deux-mesures) | les différences contre les moyennes, le biais, les limites |
| `tracer_foret` | [`meta_analyse`](#synthèse-détudes) | chaque étude avec son poids, et l'effet moyen |
| `tracer_entonnoir` | [`biais_publication`](#biais-de-publication) | l'effet de chaque étude selon sa précision |

Sans l'option `"fichier"`, la figure s'ouvre dans une fenêtre. Avec
`"fichier": "nom.png"` ou `"nom.svg"`, elle est écrite, et la fonction rend
le chemin. Options communes : `titre`, `etiquette_x`, `etiquette_y`,
`xmin`, `xmax`, `ymin`, `ymax`, `largeur`, `hauteur`, `grille`, `legende`.
Une option inconnue est une erreur.

**Une figure ne prouve rien.** Deux courbes qui ont l'air éloignées peuvent
ne l'être que par hasard : les intervalles et les tests sont dans les
fonctions de calcul.

### Tracer une survie

`tracer_survie(données)` ou `tracer_survie({"A": données, "B": données})`.

La courbe descend d'une marche à chaque événement et reste plate entre
deux : la survie estimée ne change pas quand rien n'est observé. Un petit
trait vertical marque un suivi arrêté sans événement. La courbe s'arrête au
dernier suivi : après, on ne sait rien. Sous l'axe, le nombre de sujets
encore suivis dit combien compte chaque partie : à droite, il en reste
souvent très peu, et une marche y paraît énorme pour une seule personne.

```
quet a <- {"temps": [6 sem, 7 sem, 10 sem, 15 sem, 19 sem, 25 sem], "evenements": [vrai, faux, vrai, vrai, faux, vrai]}
quet b <- {"temps": [1 sem, 3 sem, 5 sem, 8 sem, 12 sem, 13 sem], "evenements": [vrai, vrai, vrai, faux, vrai, vrai]}
dist tracer_survie({"A": a, "B": b}, {"fichier": "survie.svg", "titre": "Deux groupes"})   # → survie.svg
dist tracer_survie(a, {"fichier": "a.png", "cumul": vrai, "niveau": 90 %})                # → a.png
dist tracer_survie(a, {"fichier": "a.png", "xmax": 30 kg})                                # → ✦ tracer_survie : « xmax »
```

| Option | Effet |
|--------|-------|
| `intervalle` | bornes en tirets ; `vrai` pour une seule courbe, `faux` pour plusieurs (elles se mêlent) |
| `niveau` | celui de ces bornes (95 % par défaut) |
| `encore_suivis` | les nombres sous l'axe (`vrai` par défaut) |
| `cumul` | `vrai` : la part des événements déjà survenus (1 − S), qui monte |

Pocock et al. (2002) recommandent des courbes qui montent (`cumul`), et de
montrer l'étendue du suivi et l'incertitude.

### Tracer une courbe ROC

`tracer_roc(données)` ou `tracer_roc({"mesure A": données, "mesure B": données})`.
Options : `sens` et `niveau`, comme `courbe_roc`.

```
quet d <- {"malades": [7, 9, 4, 6], "non_malades": [2, 5, 3, 6]}
dist tracer_roc(d, {"fichier": "roc.svg"})       # → roc.svg
dist courbe_roc(d)["aire"]                       # → 0.84375
```

La légende donne l'aire et son intervalle. La diagonale est celle d'un test
qui répond au hasard. Avec deux mesures sur les **mêmes** personnes, comparer
les intervalles à l'œil ne remplace pas un test.

### Tracer une concordance

`tracer_concordance(a, b)`, aussi appelée `tracer_bland_altman`. Options :
`niveau`, et `intervalles` (`faux` : sans les bandes).

```
dist tracer_concordance([5.1, 6.2, 4.8, 7.0], [5.0, 6.5, 4.9, 6.6], {"fichier": "ecarts.svg"})   # → ecarts.svg
```

Chaque point est un sujet : la moyenne des deux méthodes en x, leur
différence en y. Trait plein : le biais ; tirets : les limites de concordance ;
bandes claires : leurs intervalles. Des points qui s'écartent vers la droite
disent que la différence grandit avec la mesure ; les limites, qui supposent
le même écart partout, conviennent alors mal.

### Tracer une synthèse d'études

`tracer_foret(études)` : le graphique en forêt. Options de `meta_analyse`
(`mesure`, `niveau`, `niveau_etudes`), et :

| Option | Effet |
|--------|-------|
| `modele` | `"aleatoire"` (par défaut) ou `"fixe"` : l'effet moyen et les poids dessinés |
| `prediction` | `faux` : sans la ligne « une étude de plus » |

```
quet essais <- {"Étude 1": [[5, 151], [8, 66]], "Étude 2": [[5, 298], [17, 286]], "Étude 3": [[12, 553], [9, 468]]}
dist tracer_foret(essais, {"fichier": "foret.svg"})                       # → foret.svg
dist tracer_foret(essais, {"fichier": "foret.svg", "modele": "fixe", "mesure": "difference_risques"})   # → foret.svg
```

Une ligne par étude : un carré sur son effet, d'**aire** proportionnelle à
son poids, et son intervalle. Le losange est l'effet moyen : ses pointes sont
les bornes de son intervalle. La barre noire est l'intervalle de prédiction :
où tomberait l'effet d'une étude de plus. La droite en tirets marque l'absence
d'effet (1 pour un rapport, 0 pour une différence). Les rapports sont sur une
échelle logarithmique, où 0,5 et 2 sont à la même distance de 1. Un carré
très léger garde 3 pixels de côté, pour rester visible.

### Tracer un entonnoir

`tracer_entonnoir(études)`. Options de
[`biais_publication`](#biais-de-publication), et `complement` (`vrai` : les
études ajoutées, d'une autre couleur).

```
quet e <- {"effets": [2.1, 2.4, 1.9, 3.5, 2.8, 4.9, 4.1], "erreurs_types": [0.2, 0.3, 0.4, 0.9, 0.8, 1.6, 1.3]}
dist tracer_entonnoir(e, {"fichier": "entonnoir.svg"})                       # → entonnoir.svg
dist tracer_entonnoir(e, {"fichier": "entonnoir.svg", "complement": vrai})   # → entonnoir.svg
```

Chaque point est une étude : son effet en x, son erreur-type en y, avec 0 en
**haut**. Les grandes études sont donc en haut, et les petites s'écartent vers
le bas. S'il n'y a ni biais ni vraie différence entre les études, 95 % des
points tombent dans le triangle. Un coin du bas vide se voit d'un coup d'œil ;
il a plusieurs causes possibles.

## Unités de chaque argument

| Fonction | Argument | Unité à écrire | Valeurs acceptées |
|----------|----------|----------------|-------------------|
| `performance_test` | `vp`, `fn`, `fp`, `vn` | aucune (effectifs entiers) | 0 à 10 milliards |
| `valeurs_predictives` | `sensibilite`, `specificite`, `prevalence` | aucune, ou `%` | 0 à 1 (0 à 100 %) |
| `courbe_roc` | `malades`, `non_malades` | la même sorte partout, ou aucune | nombres finis, au moins un par groupe |
| | `sens` | aucune | `"haut"` (par défaut) ou `"bas"` |
| `accord_kappa` | tableau | aucune (effectifs entiers) | carré, au moins 2 × 2 |
| | deux listes | aucune | textes, nombres ou booléens |
| | `poids`, `categories` | aucune | voir plus haut |
| `concordance` | les deux séries | la même sorte partout, ou aucune | nombres finis, au moins 2 paires |
| `accord_juges` | avis | aucune | textes, nombres ou booléens ; `nul` : avis manquant ; au moins 2 sujets et 2 juges |
| | effectifs (`"donnees": "effectifs"`) | aucune (effectifs entiers) | une ligne par sujet, une colonne par catégorie |
| | `poids`, `categories` | aucune | comme `accord_kappa` |
| `correlation_intraclasse` | mesures | la même sorte partout, ou aucune | nombres finis, au moins 2 sujets et 2 juges |
| | `modele` | aucune | `"accord"` (par défaut), `"coherence"` ou `"un_facteur"` |
| `alpha_cronbach` | réponses | la même sorte partout, ou aucune | nombres finis, au moins 2 personnes et 2 questions |
| `test_mcnemar` | les quatre effectifs | aucune (effectifs entiers) | 0 à 10 milliards |
| `test_fisher`, `test_khi2` | tableau | aucune (effectifs entiers) | au moins 2 × 2, sans ligne ni colonne vide |
| `test_mann_whitney` | les deux groupes | la même sorte partout, ou aucune | nombres finis, au moins un par groupe |
| `test_wilcoxon` | les deux séries, ou une série et une valeur | la même sorte partout, ou aucune | nombres finis, un de chaque par sujet |
| | `zeros` | aucune | `"gardes"` (par défaut) ou `"ecartes"` |
| `anova`, `test_kruskal_wallis` | groupes | la même sorte partout, ou aucune | au moins 2 groupes, nommés ou non |
| `comparer_deux_a_deux` | groupes | comme `anova` | au moins 2 groupes |
| | `methode`, `correction` | aucune | voir plus haut ; `correction` seulement avec `"dunn"` |
| `corriger_p` | valeurs p | aucune, ou `%` | 0 à 1, dans une liste ou avec un nom |
| `test_correlation` | chaque série | libre ; dans une série, la même sorte partout, ou aucune | nombres finis, au moins 3 paires |
| `taille_effet` | les deux séries | la même sorte partout, ou aucune | nombres finis |
| | `apparie` | aucune | `faux` (par défaut) ou `vrai` |
| `kaplan_meier`, `test_logrank`, `rapport_risques_instantanes` | `temps` | une durée (`sem`, `a`, `j`…), la même sorte partout, ou aucune | nombres finis, 0 ou plus |
| | `evenements` | aucune | `vrai` ou 1, `faux` ou 0 ; un par durée |
| `kaplan_meier` | `aux_temps` | comme `temps` | une durée ou une liste |
| `sujets_proportion` | proportion, marge | aucune, ou `%` | entre 0 et 1, exclus |
| | `population` | aucune (effectif entier) | au moins 1 |
| `sujets_deux_proportions` | les deux proportions | aucune, ou `%` | 0 à 1, différentes |
| `sujets_deux_moyennes` | différence, écart type | la même sorte, ou aucune | différence non nulle, écart type positif |
| `sujets_deux_survies` | les deux survies | aucune, ou `%` | entre 0 et 1, exclus |
| | `rapport`, `methode` | aucune | plus de 0, sauf 1 ; `"schoenfeld"` (par défaut) ou `"freedman"` |
| les trois comparaisons | `puissance`, `alpha` | aucune, ou `%` | entre 0 et 1, exclus ; `puissance` > `alpha` |
| | `ratio`, `sujets`, `bilateral`, `apparies` | aucune | 0,01 à 100 ; effectifs entiers ; `vrai` ou `faux` |
| `meta_analyse` | tableaux | aucune (effectifs entiers) | 2 × 2, exposés d'abord ; au moins 2 études |
| | `effets`, `erreurs_types` | la même sorte partout, ou aucune | erreurs-types positives |
| | `rapports` | aucune | plus de 0 |
| | `intervalles` | comme les effets | [basse, haute], l'effet entre les deux |
| `biais_publication` | études | comme `meta_analyse` | au moins 3 études |
| | `modele`, `cote` | aucune | `"aleatoire"` (par défaut) ou `"fixe"` ; `"gauche"` ou `"droite"` |
| `regression_multiple` | `valeurs` | la même sorte partout, ou aucune | nombres finis ; au moins deux sujets de plus que de facteurs |
| `regression_poisson` | `cas` | aucune (effectifs entiers) | 0 à 10 milliards, au moins un cas en tout |
| | `exposition` | une durée, un effectif… : la même sorte partout, ou aucune | plus de 0 ; 1 par ligne si elle manque |
| | `dispersion` | aucune | `"poisson"` (par défaut) ou `"estimee"` |
| `regression_logistique` | `issues` | aucune | `vrai` ou 1, `faux` ou 0 ; les deux au moins une fois |
| `modele_cox`, `verifier_cox` | `temps`, `evenements` | comme `kaplan_meier` | au moins un événement |
| les modèles | `facteurs` | libre ; dans un facteur, la même sorte partout, ou aucune | nombres, ou `vrai` et `faux` ; un par sujet |
| `verifier_cox` | `echelle`, `egalites` | aucune | voir plus haut |
| `incidence_cumulee`, `test_gray` | `temps` | comme `kaplan_meier` | nombres finis, 0 ou plus |
| | `causes` | aucune | un texte ou un entier à partir de 1 ; `faux` ou 0 : suivi arrêté |
| `incidence_cumulee` | `aux_temps` | comme `temps` | une durée ou une liste |
| tous les intervalles | `niveau` | aucune, ou `%` ; 95 % sinon | entre 0 et 1, exclus |

Une mesure manquante (`nul`) dans une liste est une erreur, sauf pour
`accord_juges`, qui compte les avis manquants et le dit : Fari n'écarte rien
en silence. Les unités sont converties (`g/L` et `mg/dL`
peuvent se mélanger) ; mélanger des mesures avec et sans unité est une
erreur. Sans unité, Fari ne peut pas voir une erreur d'unité.

## Sources

Lus pour vérifier les formules et les exemples : Bland et Altman (1986),
Giavarina (2015), Fagerland et al. (2013), Lakens (2013), Peto et al.
(1977), Zapf et al. (2016) et Tavakol et Dennick (2011), en entier ; Mokkink
et al. (2023), en partie ;
la documentation de SAS/STAT (PROC FREQ, PROC LOGISTIC et PROC LIFETEST) et
celle de R 4.7.0 ; le manuel de statistique du NIST ; un article de SUGI 22
(kappa pondéré) ; le code des paquets R epiR, contingencytables
et irrCAC.
Les tests de Fari recalculent leurs exemples chiffrés. Les tests de
comparaison de groupes et de corrélation, les tailles d'effet, le nombre de
sujets et la puissance ont aussi été comparés à SciPy ; la corrélation
intraclasse et l'alpha de Cronbach, au paquet Python pingouin ; la survie, les
modèles et la synthèse d'études, à statsmodels ; la vérification du modèle de
Cox et les risques concurrents, aux paquets R survival et cmprsk ; le biais de
publication, au paquet R metafor, sur des données tirées au hasard. Le
chapitre 13 du manuel Cochrane a été lu en ligne.

Pour les autres articles, seuls la référence et, quand il existe, le résumé
ont été vérifiés (dans PubMed le plus souvent), pas le texte complet. C'est
le cas de Simel, de DeLong, de Cohen, de Fleiss et de Newcombe : leurs
formules ont été vérifiées dans les textes ci-dessus et par des exemples
publiés. C'est aussi le cas des articles d'origine des tests de comparaison
(Fisher, Mann et Whitney, Wilcoxon, Welch, Kruskal et Wallis, Holm, Tukey,
Dunn…) et de
survie (Kaplan et Meier, Mantel, Brookmeyer et Crowley, Berry), et de ceux
sur le nombre de sujets (Casagrande, Fleiss, Schoenfeld, Freedman).

- D. G. Altman et J. M. Bland, BMJ, 1994, 308:1552,
  [doi:10.1136/bmj.308.6943.1552](https://doi.org/10.1136/bmj.308.6943.1552),
  et 309:102,
  [doi:10.1136/bmj.309.6947.102](https://doi.org/10.1136/bmj.309.6947.102).
- E. B. Wilson, J Am Stat Assoc, 1927, 22:209-212,
  [doi:10.1080/01621459.1927.10502953](https://doi.org/10.1080/01621459.1927.10502953).
- D. L. Simel, G. P. Samsa et D. B. Matchar, J Clin Epidemiol, 1991,
  44:763-770,
  [doi:10.1016/0895-4356(91)90128-V](https://doi.org/10.1016/0895-4356\(91\)90128-V).
- J. A. Hanley et B. J. McNeil, Radiology, 1982, 143:29-36,
  [doi:10.1148/radiology.143.1.7063747](https://doi.org/10.1148/radiology.143.1.7063747).
- E. R. DeLong, D. M. DeLong et D. L. Clarke-Pearson, Biometrics, 1988,
  44:837-845, [doi:10.2307/2531595](https://doi.org/10.2307/2531595).
- J. Cohen, Educ Psychol Meas, 1960, 20:37-46,
  [doi:10.1177/001316446002000104](https://doi.org/10.1177/001316446002000104),
  et Psychol Bull, 1968, 70:213-220,
  [doi:10.1037/h0026256](https://doi.org/10.1037/h0026256).
- J. L. Fleiss, J. Cohen et B. S. Everitt, Psychol Bull, 1969, 72:323-327,
  [doi:10.1037/h0028106](https://doi.org/10.1037/h0028106).
- A. R. Feinstein et D. V. Cicchetti, J Clin Epidemiol, 1990, 43:543-549,
  [doi:10.1016/0895-4356(90)90158-L](https://doi.org/10.1016/0895-4356\(90\)90158-L).
- J. M. Bland et D. G. Altman, Lancet, 1986, 1:307-310,
  [doi:10.1016/S0140-6736(86)90837-8](https://doi.org/10.1016/S0140-6736\(86\)90837-8).
- D. Giavarina, Biochem Med (Zagreb), 2015, 25:141-151,
  [doi:10.11613/BM.2015.015](https://doi.org/10.11613/BM.2015.015).
- A. Carkeet et Y. T. Goh, Stat Methods Med Res, 2018, 27:1559-1574,
  [doi:10.1177/0962280216665419](https://doi.org/10.1177/0962280216665419).
- J. L. Fleiss, Psychol Bull, 1971, 76:378-382,
  [doi:10.1037/h0031619](https://doi.org/10.1037/h0031619).
- K. Krippendorff, Educ Psychol Meas, 1970, 30:61-70,
  [doi:10.1177/001316447003000105](https://doi.org/10.1177/001316447003000105).
- A. F. Hayes et K. Krippendorff, Commun Methods Meas, 2007, 1:77-89,
  [doi:10.1080/19312450709336664](https://doi.org/10.1080/19312450709336664).
- K. L. Gwet, Br J Math Stat Psychol, 2008, 61:29-48,
  [doi:10.1348/000711006X126600](https://doi.org/10.1348/000711006X126600),
  et Educ Psychol Meas, 2021, 81:781-790,
  [doi:10.1177/0013164420973080](https://doi.org/10.1177/0013164420973080).
- A. Zapf, S. Castell, L. Morawietz et A. Karch, BMC Med Res Methodol, 2016,
  16:93, [doi:10.1186/s12874-016-0200-9](https://doi.org/10.1186/s12874-016-0200-9).
- P. E. Shrout et J. L. Fleiss, Psychol Bull, 1979, 86:420-428,
  [doi:10.1037/0033-2909.86.2.420](https://doi.org/10.1037/0033-2909.86.2.420).
- K. O. McGraw et S. P. Wong, Psychol Methods, 1996, 1:30-46,
  [doi:10.1037/1082-989X.1.1.30](https://doi.org/10.1037/1082-989X.1.1.30).
- H. C. W. de Vet, C. B. Terwee, D. L. Knol et L. M. Bouter, J Clin
  Epidemiol, 2006, 59:1033-1039,
  [doi:10.1016/j.jclinepi.2005.10.015](https://doi.org/10.1016/j.jclinepi.2005.10.015).
- L. B. Mokkink, I. Eekhout, M. Boers, C. P. M. van der Vleuten et H. C. W.
  de Vet, Patient Relat Outcome Meas, 2023, 14:193-212,
  [doi:10.2147/PROM.S398886](https://doi.org/10.2147/PROM.S398886).
- T. K. Koo et M. Y. Li, J Chiropr Med, 2016, 15:155-163,
  [doi:10.1016/j.jcm.2016.02.012](https://doi.org/10.1016/j.jcm.2016.02.012).
- J. P. Weir, J Strength Cond Res, 2005, 19:231-240,
  [doi:10.1519/15184.1](https://doi.org/10.1519/15184.1).
- L. J. Cronbach, Psychometrika, 1951, 16:297-334,
  [doi:10.1007/BF02310555](https://doi.org/10.1007/BF02310555).
- L. S. Feldt, Psychometrika, 1965, 30:357-370,
  [doi:10.1007/BF02289499](https://doi.org/10.1007/BF02289499).
- L. S. Feldt, D. J. Woodruff et F. A. Salih, Appl Psychol Meas, 1987,
  11:93-103,
  [doi:10.1177/014662168701100107](https://doi.org/10.1177/014662168701100107).
- M. Tavakol et R. Dennick, Int J Med Educ, 2011, 2:53-55,
  [doi:10.5116/ijme.4dfb.8dfd](https://doi.org/10.5116/ijme.4dfb.8dfd).
- Q. McNemar, Psychometrika, 1947, 12:153-157,
  [doi:10.1007/BF02295996](https://doi.org/10.1007/BF02295996).
- M. W. Fagerland, S. Lydersen et P. Laake, BMC Med Res Methodol, 2013,
  13:91, [doi:10.1186/1471-2288-13-91](https://doi.org/10.1186/1471-2288-13-91).
- R. G. Newcombe, *Improved confidence intervals for the difference between
  binomial proportions based on paired data*, Stat Med, 1998,
  17:2635-2650. À ne pas confondre avec son article sur les proportions
  indépendantes, la même année (17:873-890).
- SAS Institute, *SAS/STAT User's Guide*, PROC FREQ et PROC LOGISTIC.
- R. A. Fisher, J R Stat Soc, 1922, 85:87-94,
  [doi:10.2307/2340521](https://doi.org/10.2307/2340521), et 1935,
  98:39, [doi:10.2307/2342435](https://doi.org/10.2307/2342435).
- G. H. Freeman et J. H. Halton, Biometrika, 1951, 38:141-149,
  [doi:10.1093/biomet/38.1-2.141](https://doi.org/10.1093/biomet/38.1-2.141).
- S. Lydersen, M. W. Fagerland et P. Laake, Stat Med, 2009, 28:1159-1175,
  [doi:10.1002/sim.3531](https://doi.org/10.1002/sim.3531).
- K. Pearson, Philos Mag, 1900, 50:157-175,
  [doi:10.1080/14786440009463897](https://doi.org/10.1080/14786440009463897).
- W. G. Cochran, Biometrics, 1954, 10:417,
  [doi:10.2307/3001616](https://doi.org/10.2307/3001616).
- H. B. Mann et D. R. Whitney, Ann Math Stat, 1947, 18:50-60,
  [doi:10.1214/aoms/1177730491](https://doi.org/10.1214/aoms/1177730491).
- J. L. Hodges et E. L. Lehmann, Ann Math Stat, 1963, 34:598-611,
  [doi:10.1214/aoms/1177704172](https://doi.org/10.1214/aoms/1177704172).
- D. F. Bauer, J Am Stat Assoc, 1972, 67:687-690,
  [doi:10.1080/01621459.1972.10481279](https://doi.org/10.1080/01621459.1972.10481279).
- A. Hart, BMJ, 2001, 323:391-393,
  [doi:10.1136/bmj.323.7309.391](https://doi.org/10.1136/bmj.323.7309.391).
- F. Wilcoxon, Biometrics Bulletin, 1945, 1:80,
  [doi:10.2307/3001968](https://doi.org/10.2307/3001968).
- J. W. Pratt, J Am Stat Assoc, 1959, 54:655-667,
  [doi:10.1080/01621459.1959.10501526](https://doi.org/10.1080/01621459.1959.10501526).
- B. L. Welch, Biometrika, 1951, 38:330-336,
  [doi:10.1093/biomet/38.3-4.330](https://doi.org/10.1093/biomet/38.3-4.330).
- W. H. Kruskal et W. A. Wallis, J Am Stat Assoc, 1952, 47:583-621,
  [doi:10.1080/01621459.1952.10483441](https://doi.org/10.1080/01621459.1952.10483441).
- NIST/SEMATECH, *e-Handbook of Statistical Methods*, 7.4.1 et 7.4.3.
- R Core Team, documentation de R 4.7.0 : `fisher.test`, `wilcox.test`,
  `kruskal.test`, `oneway.test`. Les données de Hollander et Wolfe (1973)
  en viennent.
- S. Holm, Scand J Stat, 1979, 6:65-70.
- Y. Hochberg, Biometrika, 1988, 75:800-802,
  [doi:10.1093/biomet/75.4.800](https://doi.org/10.1093/biomet/75.4.800).
- Y. Benjamini et Y. Hochberg, J R Stat Soc B, 1995, 57:289-300,
  [doi:10.1111/j.2517-6161.1995.tb02031.x](https://doi.org/10.1111/j.2517-6161.1995.tb02031.x) ;
  Y. Benjamini et D. Yekutieli, Ann Stat, 2001, 29:1165-1188,
  [doi:10.1214/aos/1013699998](https://doi.org/10.1214/aos/1013699998).
- T. V. Perneger, BMJ, 1998, 316:1236-1238,
  [doi:10.1136/bmj.316.7139.1236](https://doi.org/10.1136/bmj.316.7139.1236).
- J. W. Tukey, Biometrics, 1949, 5:99-114 ; C. Y. Kramer, Biometrics, 1956,
  12:307-310.
- P. A. Games et J. F. Howell, J Educ Stat, 1976, 1:113-125,
  [doi:10.3102/10769986001002113](https://doi.org/10.3102/10769986001002113).
- O. J. Dunn, Technometrics, 1964, 6:241-252,
  [doi:10.1080/00401706.1964.10490181](https://doi.org/10.1080/00401706.1964.10490181).
- D. J. Best et D. E. Roberts, Appl Stat, 1975, 24:377,
  [doi:10.2307/2347111](https://doi.org/10.2307/2347111).
- D. G. Bonett et T. A. Wright, Psychometrika, 2000, 65:23-28,
  [doi:10.1007/BF02294183](https://doi.org/10.1007/BF02294183) ; exemple de
  `ci.spear`, paquet R statpsych.
- E. C. Fieller, H. O. Hartley et E. S. Pearson, Biometrika, 1957,
  44:470-481 ; exemple de real-statistics.com (intervalle de Kendall).
- D. Lakens, Front Psychol, 2013, 4:863,
  [doi:10.3389/fpsyg.2013.00863](https://doi.org/10.3389/fpsyg.2013.00863),
  en entier.
- L. V. Hedges, J Educ Stat, 1981, 6:107-128,
  [doi:10.3102/10769986006002107](https://doi.org/10.3102/10769986006002107).
- Documentation de SciPy 1.18 (`tukey_hsd`), de R 4.6.2 (`p.adjust`,
  `TukeyHSD`, `cor.test`), des paquets R rstatix (`games_howell_test`) et
  effectsize (`cohens_d`) ; GraphPad Prism (test de Dunn).
- E. L. Kaplan et P. Meier, J Am Stat Assoc, 1958, 53:457-481,
  [doi:10.1080/01621459.1958.10501452](https://doi.org/10.1080/01621459.1958.10501452).
- R. Brookmeyer et J. Crowley, Biometrics, 1982, 38:29,
  [doi:10.2307/2530286](https://doi.org/10.2307/2530286).
- E. J. Freireich et al., Blood, 1963, 21:699-716,
  [doi:10.1182/blood.V21.6.699.699](https://doi.org/10.1182/blood.V21.6.699.699).
  Les données viennent du jeu `gehan` de R (paquet MASS).
- N. Mantel, Cancer Chemother Rep, 1966, 50:163-170 (PubMed 5910392).
- R. Peto, M. C. Pike, P. Armitage et al., Br J Cancer, 1977, 35:1-39,
  [doi:10.1038/bjc.1977.1](https://doi.org/10.1038/bjc.1977.1).
- G. Berry, R. M. Kitchin et P. A. Mock, Stat Med, 1991, 10:749-755,
  [doi:10.1002/sim.4780100510](https://doi.org/10.1002/sim.4780100510).
- MedCalc et GraphPad Prism, documentation en ligne (survie).
- J. T. Casagrande, M. C. Pike et P. G. Smith, Biometrics, 1978, 34:483-486,
  [doi:10.2307/2530613](https://doi.org/10.2307/2530613).
- J. L. Fleiss, A. Tytun et H. K. Ury, Biometrics, 1980, 36:343-346
  (PubMed 26625475).
- D. A. Schoenfeld, Biometrika, 1981, 68:316-319,
  [doi:10.1093/biomet/68.1.316](https://doi.org/10.1093/biomet/68.1.316),
  et Biometrics, 1983, 39:499-503,
  [doi:10.2307/2531021](https://doi.org/10.2307/2531021).
- L. S. Freedman, Stat Med, 1982, 1:121-129,
  [doi:10.1002/sim.4780010204](https://doi.org/10.1002/sim.4780010204).
- Paquets R epiR (`epi.sssimpleestb`, `epi.sscomps`) et powerSurvEpi
  (`ssizeCT`), code et documentation ; NIST, 7.2.4.2.
- R. DerSimonian et N. Laird, Control Clin Trials, 1986, 7:177-188,
  [doi:10.1016/0197-2456(86)90046-2](https://doi.org/10.1016/0197-2456%2886%2990046-2).
- R. DerSimonian et R. Kacker, Contemp Clin Trials, 2007, 28:105-114,
  [doi:10.1016/j.cct.2006.04.004](https://doi.org/10.1016/j.cct.2006.04.004).
- J. P. T. Higgins et S. G. Thompson, Stat Med, 2002, 21:1539-1558,
  [doi:10.1002/sim.1186](https://doi.org/10.1002/sim.1186).
- J. P. T. Higgins, S. G. Thompson et D. J. Spiegelhalter, J R Stat Soc A,
  2009, 172:137-159,
  [doi:10.1111/j.1467-985X.2008.00552.x](https://doi.org/10.1111/j.1467-985X.2008.00552.x).
- W. Viechtbauer, J Stat Softw, 2010, 36(3),
  [doi:10.18637/jss.v036.i03](https://doi.org/10.18637/jss.v036.i03), et le
  site du paquet metafor.
- M. Egger, G. Davey Smith, M. Schneider et C. Minder, BMJ, 1997, 315:629-634,
  [doi:10.1136/bmj.315.7109.629](https://doi.org/10.1136/bmj.315.7109.629).
- C. B. Begg et M. Mazumdar, Biometrics, 1994, 50:1088-1101,
  [doi:10.2307/2533446](https://doi.org/10.2307/2533446).
- S. Duval et R. Tweedie, Biometrics, 2000, 56:455-463,
  [doi:10.1111/j.0006-341x.2000.00455.x](https://doi.org/10.1111/j.0006-341x.2000.00455.x).
- J. A. C. Sterne et al., BMJ, 2011, 343:d4002,
  [doi:10.1136/bmj.d4002](https://doi.org/10.1136/bmj.d4002).
- *Cochrane Handbook for Systematic Reviews of Interventions*, version 6.5,
  2024, [chapitre 13](https://www.cochrane.org/authors/handbooks-and-manuals/handbook/current/chapter-13).
- A. K. Hackshaw, Stat Methods Med Res, 1998, 7:119-136,
  [doi:10.1177/096228029800700203](https://doi.org/10.1177/096228029800700203)
  (données `dat.hackshaw1998` du paquet R metadat).
- D. R. Cox, J R Stat Soc B, 1958, 20:215-232,
  [doi:10.1111/j.2517-6161.1958.tb00292.x](https://doi.org/10.1111/j.2517-6161.1958.tb00292.x),
  et 1972, 34:187-202,
  [doi:10.1111/j.2517-6161.1972.tb00899.x](https://doi.org/10.1111/j.2517-6161.1972.tb00899.x).
- L. C. Spector et M. Mazzeo, J Econ Educ, 1980, 11:37-44,
  [doi:10.1080/00220485.1980.10844952](https://doi.org/10.1080/00220485.1980.10844952).
- N. Breslow, Biometrics, 1974, 30:89,
  [doi:10.2307/2529620](https://doi.org/10.2307/2529620).
- B. Efron, J Am Stat Assoc, 1977, 72:557-565,
  [doi:10.1080/01621459.1977.10480613](https://doi.org/10.1080/01621459.1977.10480613).
- P. Peduzzi et al., J Clin Epidemiol, 1995, 48:1503-1510,
  [doi:10.1016/0895-4356(95)00048-8](https://doi.org/10.1016/0895-4356%2895%2900048-8),
  et 1996, 49:1373-1379,
  [doi:10.1016/S0895-4356(96)00236-3](https://doi.org/10.1016/S0895-4356%2896%2900236-3).
- T. Therneau, paquet R survival : vignettes `validate` et `survival`, aides
  de `coxph` et de `cox.zph` ; jeu `ovarian`, d'après J. H. Edmonson et al.,
  Cancer Treat Rep, 1979, 63:241-247.
- J. W. Longley, J Am Stat Assoc, 1967, 62:819-841,
  [doi:10.1080/01621459.1967.10500896](https://doi.org/10.1080/01621459.1967.10500896)
  (référence seulement) ; NIST, *Statistical Reference Datasets*, « Longley ».
- R. D. Cook, Technometrics, 1977, 19:15-18,
  [doi:10.1080/00401706.1977.10489493](https://doi.org/10.1080/00401706.1977.10489493)
  (référence seulement).
- E. L. Frome et H. Checkoway, Am J Epidemiol, 1985, 121:309-323,
  [doi:10.1093/oxfordjournals.aje.a114001](https://doi.org/10.1093/oxfordjournals.aje.a114001)
  (référence seulement) ; manuel de Stata, « poisson ».
- D. Schoenfeld, Biometrika, 1982, 69:239-241,
  [doi:10.1093/biomet/69.1.239](https://doi.org/10.1093/biomet/69.1.239), et
  P. M. Grambsch et T. M. Therneau, Biometrika, 1994, 81:515-526,
  [doi:10.1093/biomet/81.3.515](https://doi.org/10.1093/biomet/81.3.515)
  (références seulement).
- F. E. Harrell, K. L. Lee et D. B. Mark, Stat Med, 1996, 15:361-387,
  [doi:10.1002/(SICI)1097-0258(19960229)15:4<361::AID-SIM168>3.0.CO;2-4](https://doi.org/10.1002/%28SICI%291097-0258%2819960229%2915%3A4%3C361%3A%3AAID-SIM168%3E3.0.CO%3B2-4)
  (référence seulement).
- O. Aalen, Ann Stat, 1978, 6:534-545,
  [doi:10.1214/aos/1176344198](https://doi.org/10.1214/aos/1176344198), et
  R. J. Gray, Ann Stat, 1988, 16:1141-1154,
  [doi:10.1214/aos/1176350951](https://doi.org/10.1214/aos/1176350951)
  (références seulement) ; paquet R cmprsk de R. J. Gray : `cuminc`.
- P. C. Austin, D. S. Lee et J. P. Fine, Circulation, 2016, 133:601-609,
  [doi:10.1161/CIRCULATIONAHA.115.017719](https://doi.org/10.1161/CIRCULATIONAHA.115.017719).
- H. Putter, M. Fiocco et R. B. Geskus, Stat Med, 2007, 26:2389-2430,
  [doi:10.1002/sim.2712](https://doi.org/10.1002/sim.2712), et V. Coviello et
  M. Boggess, Stata J, 2004, 4:103-112,
  [doi:10.1177/1536867X0400400201](https://doi.org/10.1177/1536867X0400400201)
  (références seulement).
- University of Virginia Library, *Statistical Modeling Examples in R*,
  « Survival Analysis » : les données de Freireich avec les globules blancs,
  d'après le manuel de Kleinbaum et Klein.
- S. J. Pocock, T. C. Clayton et D. G. Altman, Lancet, 2002, 359:1686-1689,
  [doi:10.1016/S0140-6736(02)08594-X](https://doi.org/10.1016/S0140-6736\(02\)08594-X)
  (résumé).
- S. Lewis et M. Clarke, BMJ, 2001, 322:1479-1480,
  [doi:10.1136/bmj.322.7300.1479](https://doi.org/10.1136/bmj.322.7300.1479)
  (référence seulement).
- *Cochrane Handbook for Systematic Reviews of Interventions*, chapitre 10,
  §10.2.1 et §10.3.3 : le graphique en forêt et l'échelle des rapports.
- Paquet R survival, aide de `plot.survfit` : escalier, marques des suivis
  arrêtés, intervalles pour une seule courbe.
