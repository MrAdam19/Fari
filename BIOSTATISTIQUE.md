# Médecine en Fari : biostatistique

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.

Six fonctions : performance d'un test, valeurs prédictives, courbe ROC,
accord de deux juges, concordance de deux mesures, test de McNemar. Les
règles communes (unités, cases à zéro, intervalles) et les autres pages
sont dans [`MEDECINE.md`](MEDECINE.md).

- [Performance d'un test](#performance-dun-test)
- [Valeurs prédictives](#valeurs-prédictives)
- [Courbe ROC](#courbe-roc)
- [Accord de deux juges](#accord-de-deux-juges)
- [Concordance de deux mesures](#concordance-de-deux-mesures)
- [Test de McNemar](#test-de-mcnemar)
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
| `test_mcnemar` | les quatre effectifs | aucune (effectifs entiers) | 0 à 10 milliards |
| tous les intervalles | `niveau` | aucune, ou `%` ; 95 % sinon | entre 0 et 1, exclus |

Une mesure manquante (`nul`) dans une liste est une erreur : Fari ne
l'écarte pas en silence. Les unités sont converties (`g/L` et `mg/dL`
peuvent se mélanger) ; mélanger des mesures avec et sans unité est une
erreur. Sans unité, Fari ne peut pas voir une erreur d'unité.

## Sources

Lus pour vérifier les formules et les exemples : Bland et Altman (1986),
Giavarina (2015) et Fagerland et al. (2013), en entier ; la documentation
de SAS/STAT (PROC FREQ et PROC LOGISTIC) ; un article de SUGI 22 (kappa
pondéré) ; le code des paquets R epiR et contingencytables. Les tests de
Fari recalculent leurs exemples chiffrés.

Pour les autres articles, seuls la référence et, quand il existe, le résumé
ont été vérifiés (dans PubMed le plus souvent), pas le texte complet. C'est
le cas de Simel, de DeLong, de Cohen, de Fleiss et de Newcombe : leurs
formules ont été vérifiées dans les textes ci-dessus et par des exemples
publiés.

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
- Q. McNemar, Psychometrika, 1947, 12:153-157,
  [doi:10.1007/BF02295996](https://doi.org/10.1007/BF02295996).
- M. W. Fagerland, S. Lydersen et P. Laake, BMC Med Res Methodol, 2013,
  13:91, [doi:10.1186/1471-2288-13-91](https://doi.org/10.1186/1471-2288-13-91).
- R. G. Newcombe, *Improved confidence intervals for the difference between
  binomial proportions based on paired data*, Stat Med, 1998,
  17:2635-2650. À ne pas confondre avec son article sur les proportions
  indépendantes, la même année (17:873-890).
- SAS Institute, *SAS/STAT User's Guide*, PROC FREQ et PROC LOGISTIC.
