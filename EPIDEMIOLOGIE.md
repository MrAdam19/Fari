# Médecine en Fari : épidémiologie

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.

Trois fonctions : prévalence, incidence, comparaison de risques. Les règles
communes (unités, cases à zéro, intervalles) et les autres pages sont dans
[`MEDECINE.md`](MEDECINE.md).

- [Prévalence](#prévalence)
- [Incidence](#incidence)
- [Comparer des risques](#comparer-des-risques)
- [Unités de chaque argument](#unités-de-chaque-argument)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur. **Toutes les données sont inventées**, sauf celles reprises d'une
publication, qui est alors citée.

## Prévalence

`prevalence(cas, population)` : la part de la population atteinte à un
moment donné.

> Formule : cas existants / population ; intervalle du score de Wilson
> (1927), sans correction de continuité.

```
dist prevalence(468, 1150)                       # → {prevalence: 40.70 %, intervalle: [37.89 %, 43.56 %], niveau: 95 %}
dist prevalence(0, 20)                           # → {prevalence: 0.000 %, intervalle: [0.000 %, 16.11 %], niveau: 95 %}
dist prevalence(5, 0)                            # → ✦ population vide
```

**Limites.** C'est une photographie : elle ne dit pas à quelle vitesse les
cas apparaissent. L'intervalle suppose un échantillon tiré au hasard dans
la population décrite.

Sources : CDC, *Principles of Epidemiology in Public Health Practice*,
3ᵉ édition, leçon 3 (468 sur 1 150 est son exemple) ; Wilson, 1927.

## Incidence

`incidence(cas, personnes-temps)` : la vitesse à laquelle les **nouveaux**
cas apparaissent. Suivre 100 personnes pendant 2 ans, ou 200 pendant 1 an,
fait 200 personnes-années, écrites `200 an`.

> Formule : nouveaux cas / personnes-temps ; intervalle exact de Garwood
> (1936) : χ²(α/2 ; 2x) / 2 et χ²(1 − α/2 ; 2x + 2) / 2 cas, divisés par
> les personnes-temps.

```
quet i <- incidence(16, 6400 an)
dist i["taux"]                                   # → 0.002500 a⁻¹
dist i["taux"] * 1000                            # → 2.5 a⁻¹
dist i["intervalle"]                             # → [0.001429 a⁻¹, 0.004060 a⁻¹]
dist incidence(0, 500 an)["intervalle"]          # → [0.000 a⁻¹, 0.007378 a⁻¹]
dist incidence(16, 6400)                         # → ✦ les personnes-temps n'ont pas d'unité
```

`a` est le symbole de l'année (365,25 jours) ; un taux de `2.5 a⁻¹` pour
1000 personnes se lit « 2,5 cas pour 1000 personnes-années ».

**Limites.** Suppose un risque constant pendant tout le suivi et des cas
indépendants : pas une maladie contagieuse qui arrive par vagues, ni
plusieurs cas chez la même personne.

Sources : CDC, leçon 3 (16 cas pour 6 400 personnes-années est son
exemple) ; Garwood, 1936.

## Comparer des risques

`comparer_risques({"cas_exposes", "total_exposes", "cas_non_exposes",
"total_non_exposes"})` : le total d'un groupe compte ses cas **et** ses
non-cas.

Avec a cas sur n₁ exposés et c cas sur n₂ non exposés, b = n₁ − a et
d = n₂ − c :

| Mesure | Formule | Méthode de l'intervalle |
|--------|---------|-------------------------|
| différence de risques | a/n₁ − c/n₂ | **Newcombe (1998), méthode 10** : combine les intervalles de Wilson des deux risques, sans correction de continuité |
| risque relatif | (a/n₁) / (c/n₂) | Katz et al. (1978) : logarithme, erreur-type √(1/a − 1/n₁ + 1/c − 1/n₂) |
| rapport de cotes | a·d / (b·c) | Woolf (1955) : logarithme, erreur-type √(1/a + 1/b + 1/c + 1/d) |

```
quet c <- comparer_risques({"cas_exposes": 26, "total_exposes": 273, "cas_non_exposes": 44, "total_non_exposes": 1046})
dist [c["risque_exposes"], c["risque_non_exposes"]]   # → [9.524 %, 4.207 %]
dist c["difference_risques"]                     # → 5.317 %
dist c["intervalle_difference"]                  # → [2.062 %, 9.518 %]
dist c["risque_relatif"]                         # → 2.26407
dist c["intervalle_risque_relatif"]              # → [1.42048, 3.60863]
dist c["rapport_cotes"]                          # → 2.39713
dist c["intervalle_rapport_cotes"]               # → [1.44752, 3.96971]
```

La différence de risques est en **points** de pourcentage : 9,524 % −
4,207 % = 5,317 points. Ces effectifs sont ceux de Bland, qui trouve 2,26
(1,42 à 3,61) et 2,40 (1,45 à 3,97).

Avec une case à zéro, ce qui n'existe pas vaut `nul`, avec la raison ; la
différence de risques et son intervalle existent toujours :

```
quet z <- comparer_risques({"cas_exposes": 5, "total_exposes": 50, "cas_non_exposes": 0, "total_non_exposes": 50})
dist [z["risque_relatif"], z["rapport_cotes"]]   # → [nul, nul]
dist z["indefinis"][1]                           # → risque relatif indéfini : aucun cas chez les non exposés (division par zéro)
dist z["intervalle_difference"]                  # → [0.8975 %, 21.36 %]
dist comparer_risques({"cas_exposes": 0, "total_exposes": 0, "cas_non_exposes": 3, "total_non_exposes": 50})   # → ✦ groupe des exposés vide
```

**Limites.**

- **En étude cas-témoins, seul le rapport de cotes est interprétable.**
  Les nombres de cas et de témoins y sont choisis par l'enquête : les
  risques, leur différence et le risque relatif calculés ici n'ont alors
  aucun sens, même si Fari les affiche.
- Une association n'est pas une cause : une autre différence entre les deux
  groupes peut l'expliquer.
- Avec très peu de cas, les intervalles sont peu fiables, surtout celui du
  risque relatif : celui de Katz ne s'approche du niveau annoncé que pour de
  grands échantillons (Fagerland et al., 2015).
- Le rapport de cotes n'est proche du risque relatif que si la maladie est
  rare dans les deux groupes.

Sources : Newcombe, 1998 ; Katz et al., 1978 ; Woolf, 1955 ; CDC, leçon 3
(cas-témoins) ; Bland, cours de l'université d'York (exemple).

## Unités de chaque argument

| Fonction | Argument | Unité à écrire | Bornes acceptées |
|----------|----------|----------------|------------------|
| `prevalence` | cas, population | aucune (effectifs entiers) | cas ≤ population |
| `incidence` | cas | aucune (effectif entier) | 0 à 10 milliards |
| | personnes-temps | durée : `an`, `j`… | plus de 0 |
| `comparer_risques` | les quatre effectifs | aucune (effectifs entiers) | cas ≤ total |
| tous les intervalles | `niveau` | aucune, ou `%` ; 95 % sinon | entre 0 et 1, exclus |

## Sources

Lus pour vérifier les formules : CDC, Bland, Wilson, Garwood, Fagerland et
al. Quand ils donnent un exemple chiffré, les tests de Fari le recalculent.

Pour les autres articles, seuls la référence et, quand il existe, le résumé
ont été vérifiés (dans PubMed le plus souvent), pas le texte complet. C'est
le cas de Newcombe (1998), de son erratum, de Katz et de Woolf : leurs
méthodes ont été vérifiées dans Fagerland et al., qui les décrivent et en
donnent un exemple.

- E. B. Wilson, J Am Stat Assoc, 1927, 22:209-212,
  [doi:10.1080/01621459.1927.10502953](https://doi.org/10.1080/01621459.1927.10502953).
- F. Garwood, Biometrika, 1936, 28:437-442.
- R. G. Newcombe, *Interval estimation for the difference between
  independent proportions: comparison of eleven methods*, Stat Med, 1998,
  17:873-890 ; erratum, 1999, 18:1293. À ne pas confondre avec son article
  sur les données appariées, la même année (17:2635-2650).
- D. Katz et al., Biometrics, 1978, 34:469-474,
  [doi:10.2307/2530610](https://doi.org/10.2307/2530610).
- B. Woolf, Ann Hum Genet, 1955, 19:251-253,
  [doi:10.1111/j.1469-1809.1955.tb01348.x](https://doi.org/10.1111/j.1469-1809.1955.tb01348.x).
- M. W. Fagerland, S. Lydersen et P. Laake, Stat Methods Med Res, 2015,
  24:224-254,
  [doi:10.1177/0962280211415469](https://doi.org/10.1177/0962280211415469).
- CDC, *Principles of Epidemiology in Public Health Practice*, 3ᵉ édition,
  [leçon 3](https://archive.cdc.gov/www_cdc_gov/csels/dsepd/ss1978/lesson3/section2.html).
- J. M. Bland, [notes de cours](https://www-users.york.ac.uk/~mb55/msc/applbio/week8/relodds_text.pdf),
  université d'York, 2006.
