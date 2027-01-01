# Médecine en Fari : épidémiologie

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu cette page ni ses fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Douze fonctions : compter les cas, comparer deux groupes, tenir compte de l'âge
ou d'un autre facteur, calculer une espérance de vie ou des années de vie
perdues. Les règles communes (unités, cases à zéro, intervalles) et les autres
pages sont dans
[`MEDECINE.md`](MEDECINE.md).

- [Prévalence](#prévalence)
- [Prévalence corrigée](#prévalence-corrigée)
- [Incidence](#incidence)
- [Comparer des risques](#comparer-des-risques)
- [Comparer des taux](#comparer-des-taux)
- [Mesures d'impact](#mesures-dimpact)
- [Taux standardisés](#taux-standardisés)
- [Mantel et Haenszel](#mantel-et-haenszel)
- [Table de mortalité](#table-de-mortalité)
- [Années de vie perdues](#années-de-vie-perdues)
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

## Prévalence corrigée

`prevalence_corrigee(positifs, testés, test)` : un test manque des malades et
désigne des gens qui ne le sont pas. La part de positifs n'est donc pas la
part de malades ; quand on sait ce que vaut le test, on passe de l'une à
l'autre. C'est un calcul sur une **population**, pas sur une personne.

> Formule (Rogan et Gladen, 1978) : prévalence = (part de positifs +
> spécificité − 1) / (sensibilité + spécificité − 1). Intervalle : celui de
> Wilson pour la part de positifs, transformé de la même façon, si la
> sensibilité et la spécificité sont connues ; celui de Lang et Reiczigel
> (2014) si elles sont estimées par un essai.

```
quet p <- prevalence_corrigee(45, 150, {"sensibilite": 96 %, "specificite": 89 %})
dist [p["apparente"], p["prevalence"], p["intervalle"]]     # → [30.00 %, 22.35 %, [14.40 %, 31.48 %]]
quet q <- prevalence_corrigee(259, 509, {"vp": 84, "fn": 43, "vn": 96, "fp": 13})
dist [q["sensibilite"], q["specificite"]]                   # → [66.14 %, 88.07 %]
dist [q["prevalence"], q["intervalle"]]                     # → [71.86 %, [58.49 %, 86.65 %]]
dist prevalence_corrigee(45, 150, {"sensibilite": 50 %, "specificite": 50 %})   # → ✦ pas mieux que le hasard
```

Le premier exemple est celui du paquet epiR (22 %, de 14 à 32 %), le second
celui de Lang et Reiczigel (de 0,58 à 0,87). Avec les effectifs de l'essai du
test (`vp`, `fn`, `vn`, `fp`, comme pour
[`performance_test`](BIOSTATISTIQUE.md#performance-dun-test)), l'intervalle
tient compte de ce que ces deux parts sont mal connues : il est plus large, et
plus honnête.

**Limites.** Le résultat dépend beaucoup de la spécificité quand la maladie
est rare : si 1 % des gens sains sont positifs par erreur et que 2 % de la
population est positive, la moitié des positifs sont faux. Un calcul peut
donner moins de 0 : Fari s'arrête à 0 et dit dans `remarques` ce que valait
le calcul. Si tout l'intervalle tombe sous 0 ou au-dessus de 100 %, il vaut
`nul` : les données contredisent ce qu'on croit savoir du test. La sensibilité et la spécificité doivent avoir été mesurées chez
des gens qui ressemblent à cette population.

Sources : Rogan et Gladen, 1978 ; Lang et Reiczigel, 2014 ; paquets R asht
(formule et exemples) et epiR.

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

## Comparer des taux

`comparer_taux({"cas_exposes", "temps_exposes", "cas_non_exposes",
"temps_non_exposes"})` : comme `comparer_risques`, quand les personnes ne
sont pas suivies aussi longtemps. Les `temps` sont des personnes-temps,
comme pour [`incidence`](#incidence).

> Formules, avec x₁ cas pour t₁ personnes-temps et x₂ pour t₂ : rapport
> (x₁/t₁) / (x₂/t₂), intervalle exact à nombre total de cas fixé (x₁ suit
> alors une loi binomiale : bornes de Clopper et Pearson, 1934). Différence
> x₁/t₁ − x₂/t₂, intervalle qui combine ceux du score des deux taux (Zou et
> Donner, 2008), comme la méthode de Newcombe pour deux risques. p : somme
> des probabilités des résultats aussi peu probables que celui observé, ou
> moins.

```
quet t <- comparer_taux({"cas_exposes": 11, "temps_exposes": 800 an, "cas_non_exposes": 21, "temps_non_exposes": 3011 an})
dist [t["taux_exposes"], t["taux_non_exposes"]]  # → [0.01375 a⁻¹, 0.006974 a⁻¹]
dist t["rapport_taux"]                           # → 1.97149
dist t["intervalle_rapport"]                     # → [0.858426, 4.27727]
dist t["intervalle_difference"]                  # → [-0.0003288 a⁻¹, 0.01791 a⁻¹]
dist t["p_valeur"]                               # → 0.0796686
```

Ce sont des cancers du poumon à Fredericia et dans trois autres villes
danoises ; R donne les mêmes nombres (`poisson.test` : 1,97, de 0,858 à
4,277, p = 0,0797). Sans aucun cas chez les non exposés, le rapport vaut
`nul`, et `indefinis` donne la borne basse de son intervalle.

**Limites.** Suppose des cas indépendants et un risque constant pendant le
suivi, comme `incidence`. L'intervalle exact est prudent : il est souvent
plus large que nécessaire.

Sources : Clopper et Pearson, 1934 ; Zou et Donner, 2008 ; documentation de
R, `poisson.test`.

## Mesures d'impact

`mesures_impact(données, options)` : les mêmes données que
[`comparer_risques`](#comparer-des-risques), pour une autre question :
combien de cas l'exposition ajoute-t-elle, ou évite-t-elle ?

| Résultat | Formule | Intervalle |
|----------|---------|------------|
| `part_attribuable` : part des cas des exposés en trop | 1 − 1/RR | celui du risque relatif (Katz), transformé |
| `part_evitee` : part des cas évités chez les exposés | 1 − RR | le même |
| `part_population` : part de tous les cas en trop | 1 − (risque des non exposés) / (risque de tous) | Jewell (2004), sur le logarithme de 1 − part |
| la même, avec l'option `part_exposee` = p | p(RR − 1) / (1 + p(RR − 1)) (Levin, 1953) | bornes du risque relatif, transformées |
| `sujets_par_cas` : combien d'exposés pour un cas de plus ou de moins | 1 / \|différence de risques\| | inverse de celui de Newcombe (Altman, 1998) |

```
quet chats <- {"cas_exposes": 13, "total_exposes": 2176, "cas_non_exposes": 5, "total_non_exposes": 3354}
quet m <- mesures_impact(chats)
dist [m["part_attribuable"], m["intervalle_attribuable"]]   # → [75.05 %, [30.11 %, 91.09 %]]
dist [m["part_population"], m["intervalle_population"]]     # → [54.20 %, [3.614 %, 78.24 %]]
dist [m["sujets_par_cas"], m["sens"]]            # → [223.04, "un cas de plus"]
quet v <- mesures_impact({"cas_exposes": 18, "total_exposes": 152, "cas_non_exposes": 3, "total_non_exposes": 7})
dist [v["part_evitee"], v["sens"]]               # → [72.37 %, "un cas de moins"]
```

Le premier exemple est celui de la documentation d'epiR (croquettes et
maladie urinaire du chat). Le second est celui du CDC, leçon 3 : une
épidémie de varicelle où les « exposés » sont les vaccinés.

Options : `part_exposee` (la part d'exposés dans la population, si on la
connaît) ; `etude`, `"cohorte"` ou `"cas-temoins"` : dans ce dernier cas le
rapport de cotes remplace le risque relatif, les témoins représentent la
population, et `sujets_par_cas` vaut `nul`.

Quand la différence de risques peut être nulle, l'intervalle de
`sujets_par_cas` passe par l'infini : il vaut `nul`, et `indefinis` donne ses
deux bouts.

```
quet n <- mesures_impact({"cas_exposes": 15, "total_exposes": 100, "cas_non_exposes": 20, "total_non_exposes": 100})
dist [n["sujets_par_cas"], n["intervalle_sujets"]]   # → [20.0, nul]
dist n["indefinis"][1]                           # → intervalle du nombre de sujets indéfini : les deux risques sont peut-être égaux ; il va de un cas de moins pour 6.43 exposés à un cas de plus pour 17.76 exposés, en passant par l'infini (aucun effet)
```

**Limites.**

- « En trop » n'a de sens que si l'exposition est **la cause** des cas : le
  calcul ne le montre pas. Une part négative veut dire l'inverse : si
  `part_attribuable` est négative, lire `part_evitee`.
- Sans `part_exposee`, `part_population` suppose que l'étude a la même part
  d'exposés que la population. C'est faux quand l'enquête a choisi la taille
  des deux groupes, comme dans un essai.
- Avec `part_exposee`, l'intervalle ne tient compte que de l'incertitude du
  risque relatif.
- `sujets_par_cas` vaut pour la durée de l'étude et le risque de ses
  participants, pas ailleurs.

Sources : Miettinen, 1974 ; Levin, 1953 ; Hanley, 2001 ; Altman, 1998 ;
epiR (formules de Jewell) ; CDC, leçon 3.

## Taux standardisés

Une population âgée a plus de décès qu'une population jeune, même si l'on y
meurt moins à chaque âge. Standardiser, c'est comparer « à âges égaux ».

### Standardisation directe

`standardisation_directe({"cas", "personnes_temps", "population_type"})` :
trois listes, une valeur par tranche d'âge, dans le même ordre. Le taux
obtenu est celui qu'aurait la population si elle avait les âges de la
population type.

> Formules : Σ wᵢ·(casᵢ/tempsᵢ), où wᵢ est la part de la tranche i dans la
> population type. Intervalle « gamma » de Fay et Feuer (1997), plutôt trop
> large que trop étroit.

```
quet type <- [319933, 931318, 786511, 488235, 237863, 61313]
quet rang1 <- {"cas": [107, 141, 60, 40, 39, 25], "personnes_temps": [n * 1 an por cadhuna n in [230061, 329449, 114920, 39487, 14208, 3052]], "population_type": type}
quet s <- standardisation_directe(rang1)
dist (s["taux"] * 100000).chiffres(4)            # → 92.30 a⁻¹
dist s["intervalle"]                             # → [0.0008044 a⁻¹, 0.001058 a⁻¹]
dist (s["taux_brut"] * 100000).chiffres(4)       # → 56.35 a⁻¹
```

C'est la première ligne du tableau 1 de Fay et Feuer : la trisomie 21 chez
les premiers-nés du Michigan, selon l'âge de la mère, pour 100 000
naissances (92,3, de 80,4 à 105,8). Une naissance y compte pour « 1 an ».
`taux_tranches` donne le taux de chaque tranche.

**Limites.** Le taux standardisé dépend de la population type : il sert à
comparer des populations entre elles, avec la **même**, pas à dire combien
de personnes tombent malades. Il peut cacher une différence qui change de
sens selon l'âge : regarder aussi `taux_tranches`.

### Populations types

`population_type(nom, âges)` : une population type publiée, réunie selon les
tranches d'âge de l'étude. `âges` est le début de chaque tranche ; la
dernière est ouverte, sauf avec l'option `{"fin": 75}`. Sans `âges`, toutes
les tranches publiées.

| Nom | Population | Tranches |
|-----|------------|----------|
| `"oms_2026"` | monde, moyenne prévue de 2026 à 2050 : la population type de l'OMS depuis septembre 2026 | 0, 5, 10… 85 ans |
| `"oms_2001"` | monde, moyenne de 2000 à 2025 : l'ancienne population type de l'OMS | 0, 5, 10… 100 ans |
| `"europe_2013"` | Europe, Eurostat | 0, 1, 5, 10… 95 ans |
| `"europe_1976"` | Europe, l'ancienne | 0, 1, 5, 10… 85 ans |
| `"segi"` | monde, Segi (1960), d'après 46 pays : bien plus jeune que le monde d'aujourd'hui | 0, 5, 10… 85 ans |

```
quet ages <- [0, 45, 65]
quet p <- population_type("oms_2026", ages)
dist p["poids"]                                  # → [62700, 22170, 15150]
quet s <- standardisation_directe({"cas": [12, 45, 160], "personnes_temps": [50000 an, 20000 an, 8000 an], "population_type": p["poids"]})
dist (s["taux"] * 100000).chiffres(4)            # → 367.9 a⁻¹
quet autre <- population_type("segi", ages)["poids"]
quet s <- standardisation_directe({"cas": [12, 45, 160], "personnes_temps": [50000 an, 20000 an, 8000 an], "population_type": autre})
dist (s["taux"] * 100000).chiffres(4)            # → 200.5 a⁻¹
dist population_type("oms_2026", [0, 1, 5])      # → ✦ 1 an n'est pas une limite
```

Les poids sont pour 100 000 personnes, à l'arrondi de la publication près
(ceux de l'OMS de 2026 font 100 020). **Deux taux calculés avec deux
populations types ne se comparent pas** : ici, les mêmes données donnent
presque le double, parce que la population de 2026 est plus âgée. L'OMS le
dit de sa nouvelle population : elle remplace celle de 2001 pour tous ses
calculs, et aucune n'est « la bonne », le choix est une convention.

Sources : OMS, 2026 (tableau 1) ; Ahmad et al., 2001 ; Eurostat, 2013.

### Standardisation indirecte

`standardisation_indirecte(données)` : combien de cas aurait-on eus avec les
taux d'une population de référence ? À préférer quand il y a peu de cas par
tranche, ou quand on n'en connaît que le total.

| Nom | Contenu |
|-----|---------|
| `cas` | le total, ou une liste par tranche |
| `personnes_temps` | une liste par tranche |
| `cas_reference` et `temps_reference` | deux listes par tranche ; |
| ou `taux_reference` | ou les taux eux-mêmes : `12 / (1000 an)` |

> Formules : attendus = Σ tempsᵢ × taux de référenceᵢ ; rapport =
> observés / attendus (souvent noté SMR). Intervalle exact de Garwood
> (1936), divisé par les attendus (Ulm, 1990) ; p exacte (Poisson). Taux
> ajusté = rapport × taux brut de la référence.

```
quet i <- standardisation_indirecte({"cas": 25, "personnes_temps": [9000 an, 4000 an], "cas_reference": [20, 240], "temps_reference": [90000 an, 60000 an]})
dist [i["observes"], i["attendus"]]              # → [25, 18.0]
dist [i["rapport"], i["intervalle"]]             # → [1.38889, [0.898816, 2.05027]]
dist i["p_valeur"]                               # → 0.0986265
```

**Limites.** Un rapport compare une population à la référence. Deux rapports
ne se comparent pas entre eux si les âges des deux populations diffèrent
beaucoup. L'intervalle fait comme si les taux de référence étaient connus
exactement.

Sources : Fay et Feuer, 1997 ; Ulm, 1990 ; documentation du paquet R
epitools (données de Fleiss et de Selvin).

## Mantel et Haenszel

`mantel_haenszel(strates)` : comparer exposés et non exposés à l'intérieur
de groupes semblables (même âge, même hôpital…), les **strates**, puis
réunir ces comparaisons en une seule mesure. Une strate est un tableau
`[[cas, non-cas], [cas, non-cas]]`, exposés d'abord, ou les quatre effectifs
de `comparer_risques`.

> Formules, avec a, b (cas et non-cas exposés), c, d (non exposés),
> n₁ = a + b, n₂ = c + d et n = n₁ + n₂ dans chaque strate :
> rapport de cotes Σ(ad/n) / Σ(bc/n), intervalle de Robins, Breslow et
> Greenland (1986) ; risque relatif Σ(a·n₂/n) / Σ(c·n₁/n), intervalle de
> Greenland et Robins (1985) ; différence Σ((a·n₂ − c·n₁)/n) / Σ(n₁n₂/n),
> variance de Sato. χ² de Mantel et Haenszel (1959), sans puis avec
> correction de continuité. `homogeneite` : test de Breslow et Day (1980),
> corrigé par Tarone (1985).

```
quet berkeley <- {"A": [[512, 313], [89, 19]], "B": [[353, 207], [17, 8]], "C": [[120, 205], [202, 391]], "D": [[138, 279], [131, 244]], "E": [[53, 138], [94, 299]], "F": [[22, 351], [24, 317]]}
quet m <- mantel_haenszel(berkeley)
dist m["rapport_cotes_brut"]                     # → 1.84108
dist [m["rapport_cotes"], m["intervalle_rapport_cotes"]]   # → [0.904697, [0.771907, 1.06033]]
dist m["rapports_cotes_strates"]                 # → [0.349212, 0.802501, 1.13306, 0.921284, 1.22163, 0.827873]
dist [m["khi2_corrige"], m["p_corrigee"]]        # → [1.42695, 0.232263]
dist [m["homogeneite"], m["ddl_homogeneite"], m["p_homogeneite"]]   # → [18.8255, 5, 0.0020714]
```

Un exemple célèbre : les admissions à l'université de Berkeley en 1973,
hommes d'abord, « cas » voulant dire « admis ». En tout, les hommes
semblaient bien plus souvent admis (1,84) ; département par département, non
(0,90) : les femmes demandaient plus souvent les départements difficiles.
R donne les mêmes nombres (`mantelhaen.test`).

**Limites.** Une seule mesure ne résume bien les strates que si l'effet est
à peu près le même partout. Le test d'homogénéité le contrôle, mais il voit
mal les différences quand les strates sont petites ; ici, il les voit
(département A). La méthode ne corrige que ce qui définit les strates. En
étude cas-témoins, seul le rapport de cotes est interprétable. Une strate
où il manque les exposés, les non-exposés, les cas ou les non-cas ne dit
rien du rapport de cotes : Fari le dit dans `remarques`.

Sources : Mantel et Haenszel, 1959 ; Robins, Breslow et Greenland, 1986 ;
Greenland et Robins, 1985 ; Breslow et Day, 1980 ; Tarone, 1985 ;
documentation de R, `mantelhaen.test` ; epiR.

## Table de mortalité

`table_mortalite({"ages", "deces", "personnes_temps"})` : l'espérance de
vie, d'après les décès d'une année. `ages` est le début de chaque tranche, en
années ; la dernière est ouverte (« 80 ans et plus »).

> Formules (Chiang), avec m = décès / personnes-années, n la largeur de la
> tranche et f la part de la tranche vécue par ceux qui y meurent :
> quotient q = n·m / (1 + n(1 − f)m) ; années vécues
> L = n·(survivants à la fin + f × décès), et survivants / m dans la dernière
> tranche ; espérance = années restant à vivre / survivants. f = 0,5, sauf
> pour la première année de la vie : 0,1. Intervalle : variance de Chiang,
> avec celle de Silcocks et al. (2001) pour la dernière tranche.

```
quet t <- table_mortalite({"ages": [0, 20, 40, 60, 80], "deces": [30, 40, 120, 900, 2000], "personnes_temps": [20000 an, 25000 an, 24000 an, 20000 an, 9000 an]})
dist [t["esperance"], t["intervalle"]]           # → [69.89 a, [68.98 a, 70.80 a]]
dist t["quotients"]                              # → [0.0295567, 0.0314961, 0.0952381, 0.62069, 1.0]
dist t["survivants"]                             # → [100000.0, 97044.3, 93987.8, 85036.6, 32255.3]
dist t["esperances"]                             # → [69.89 a, 51.71 a, 33.07 a, 15.50 a, 4.500 a]
```

`survivants` part de 100 000 naissances ; `esperances` donne les années
restant à vivre à chaque âge. Ces données sont inventées. Les tests de Fari
refont l'exemple de Santé publique d'Angleterre (80,17 ans, de 79,88 à
80,46). L'option `fractions` remplace f : une valeur par tranche fermée.

**Limites.** Ce n'est pas une prédiction : c'est la durée de vie moyenne de
gens qui connaîtraient toute leur vie la mortalité de **cette** année-là.
Des tranches très larges, comme ici, donnent un résultat grossier : prendre
0, 1, 5, 10… 85 ou 90 ans. Sous 5 000 personnes-années, l'espérance est
surestimée et son intervalle peu sûr (Eayres et Williams, 2004) : Fari le dit
dans `remarques`.

Sources : Silcocks et al., 2001 ; Eayres et Williams, 2004 ; paquet R
PHEindicatormethods (formules et exemple).

## Années de vie perdues

`annees_vie_perdues(données, {"limite": 65})` : un décès à 20 ans et un décès
à 85 ans comptent pareil dans un taux de mortalité. Ici, chaque décès compte
pour les années qu'il a fait perdre. C'est une mesure de **population**, pour
comparer des causes de décès ou des régions.

| Nom | Contenu |
|-----|---------|
| `ages` | le début de chaque tranche, en années ; la dernière est ouverte |
| `deces` | les décès de chaque tranche |
| `personnes_temps` | facultatif : pour avoir un taux |
| `population_type` | facultatif : pour avoir un taux standardisé |

Il faut dire jusqu'où compter ; Fari ne choisit pas à votre place :

| Option | Années perdues par un décès |
|--------|------------------------------|
| `limite` | de l'âge du décès jusqu'à cette limite (65, 70, 75 ans…) ; rien après |
| `reference` | `"oms_2026"` : la table de l'OMS, la même partout dans le monde |
| `esperances` | une durée par tranche : l'espérance de vie qui restait à cet âge |

> Formules : années = Σ décèsᵢ × perteᵢ. Avec `limite`, perte = limite − âge
> au milieu de la tranche (CDC) ; l'option `fractions` place cet âge
> ailleurs, comme pour [`table_mortalite`](#table-de-mortalité). Taux =
> années / personnes-temps des tranches comptées ; taux standardisé :
> Σ wᵢ·(annéesᵢ/tempsᵢ), wᵢ la part de la tranche dans la population type,
> jusqu'à la limite.

```
quet ages <- [0, 5, 15, 25, 35, 45, 55, 65]
quet temps <- [n * 1000 an por cadhuna n in [19597, 41037, 40590, 39928, 44917, 40084, 26602, 35602]]
quet leucemie <- {"ages": ages, "deces": [125, 316, 472, 471, 767, 1459, 2611, 15277], "personnes_temps": temps}
quet vih <- {"ages": ages, "deces": [12, 25, 178, 1839, 5707, 4474, 1347, 509], "personnes_temps": temps}
quet l <- annees_vie_perdues(leucemie, {"limite": 65})
quet v <- annees_vie_perdues(vih, {"limite": 65})
dist [l["annees"], l["deces"], l["moyenne"]]     # → [117032.5 a, 6221, 18.81 a]
dist [v["annees"], v["deces"], v["moyenne"]]     # → [291020 a, 13582, 21.43 a]
dist [l["taux"] * 1000, v["taux"] * 1000]        # → [0.463027, 1.15139]
dist annees_vie_perdues(leucemie, {"limite": 70})   # → ✦ la dernière tranche (65 ans et plus) est ouverte
```

C'est l'exemple du CDC : aux États-Unis, en 2002, la leucémie a causé plus de
décès que le VIH (21 498 et 14 095), mais le VIH a fait perdre plus de deux
fois plus d'années avant 65 ans (0,5 et 1,2 pour 1 000 personnes), parce qu'il
touchait des gens plus jeunes. `deces` ne compte que ceux d'avant la limite.

```
quet a <- {"ages": [60, 65, 70, 75, 80, 85], "deces": [10, 20, 30, 40, 50, 60]}
quet w <- annees_vie_perdues(a, {"reference": "oms_2026"})
dist [w["annees"], w["annees_par_deces"]]        # → [3260.4 a, [30.92 a, 26.21 a, 21.62 a, 17.19 a, 13.08 a, 7.28 a]]
```

La table de l'OMS suit la plus longue vie prévue dans un pays en 2050 (92,7
ans à la naissance). Ses tranches commencent à 0, 28 jours, 1, 5, 10… 85 ans ;
pour d'autres tranches, écrire `esperances`.

**Limites.** Compter jusqu'à 65 ans, c'est décider que les décès d'après ne
comptent pas : le résultat dépend de ce choix, et deux totaux avec deux
limites ne se comparent pas. Le milieu de la tranche est une approximation ;
elle est mauvaise pour la première année de vie, où les décès arrivent tôt.
Le total ne dit rien d'une personne : personne n'avait « droit » à cette
durée. Il n'y a pas d'intervalle.

Sources : CDC, *Principles of Epidemiology*, leçon 3, section 3 (méthode et
exemple) ; Romeder et McWhinnie, 1977 ; OMS, *WHO methods and data sources for
global burden of disease estimates 2000-2023*, 2026 (tableau 2.1).

## Unités de chaque argument

| Fonction | Argument | Unité à écrire | Bornes acceptées |
|----------|----------|----------------|------------------|
| `prevalence` | cas, population | aucune (effectifs entiers) | cas ≤ population |
| `prevalence_corrigee` | positifs, testés | aucune (effectifs entiers) | positifs ≤ testés |
| | `sensibilite`, `specificite` | aucune, ou `%` | 0 à 1, plus de 1 à elles deux |
| | `vp`, `fn`, `vn`, `fp` | aucune (effectifs entiers) | au moins un malade et un non-malade |
| `incidence` | cas | aucune (effectif entier) | 0 à 10 milliards |
| | personnes-temps | durée : `an`, `j`… | plus de 0 |
| `comparer_risques` | les quatre effectifs | aucune (effectifs entiers) | cas ≤ total |
| `comparer_taux` | cas | aucune (effectifs entiers) | 0 à 10 milliards |
| | temps | durée : `an`, `j`… | plus de 0 |
| `mesures_impact` | les quatre effectifs | aucune (effectifs entiers) | cas ≤ total |
| | `part_exposee` | aucune, ou `%` | 0 à 1 |
| `population_type` | âges, `fin` | aucune (années), ou durée | des limites de la population type |
| `standardisation_directe` | `cas` | aucune (effectifs entiers) | 0 à 10 milliards |
| | `personnes_temps` | durée : `an`, `j`… | plus de 0 |
| | `population_type` | aucune (personnes ou poids) | 0 ou plus, pas tous nuls |
| `standardisation_indirecte` | `cas`, `cas_reference` | aucune (effectifs entiers) | 0 à 10 milliards |
| | `personnes_temps`, `temps_reference` | durée : `an`, `j`… | plus de 0 |
| | `taux_reference` | inverse d'une durée : `12 / (1000 an)` | 0 ou plus |
| `mantel_haenszel` | les cases | aucune (effectifs entiers) | 0 à 10 milliards |
| `table_mortalite` | `ages` | aucune (années), ou durée | 0 à 150 ans, croissants |
| | `deces` | aucune (effectifs entiers) | au moins 1 dans la dernière tranche |
| | `personnes_temps` | durée : `an`, `j`… | plus de 0 |
| | `fractions` | aucune, ou `%` | 0 à 1 |
| `annees_vie_perdues` | `ages`, `limite` | aucune (années), ou durée | 0 à 150 ans, croissants |
| | `deces` | aucune (effectifs entiers) | 0 à 10 milliards |
| | `personnes_temps` | durée : `an`, `j`… | plus de 0 |
| | `population_type` | aucune (personnes ou poids) | 0 ou plus, pas tous nuls |
| | `esperances` | aucune (années), ou durée | 0 à 150 ans |
| | `fractions` | aucune, ou `%` | 0 à 1 |
| tous les intervalles | `niveau` | aucune, ou `%` ; 95 % sinon | entre 0 et 1, exclus |

## Sources

Lus pour vérifier les formules : CDC, Bland, Wilson, Garwood, Fagerland et
al. ; la documentation et le code de R (`poisson.test`, `mantelhaen.test`) et
de ses paquets epitools, asht, epiR et PHEindicatormethods. Quand ils donnent
un exemple chiffré, les tests de Fari le recalculent. Les six fonctions qui
vont de `mesures_impact` à `table_mortalite` ont aussi été comparées à SciPy et
statsmodels, sur des données tirées au hasard. Les populations types et la table
de l'OMS ont été recopiées des documents de l'OMS et d'Eurostat ci-dessous.

Pour les autres articles, seuls la référence et, quand il existe, le résumé
ont été vérifiés (dans PubMed le plus souvent), pas le texte complet. C'est
le cas de Newcombe (1998), de son erratum, de Katz et de Woolf : leurs
méthodes ont été vérifiées dans Fagerland et al., qui les décrivent et en
donnent un exemple. C'est aussi le cas de Fay et Feuer, Ulm, Zou et Donner,
Miettinen, Levin, Hanley, Altman, Mantel et Haenszel, Robins et al.,
Greenland et Robins, Breslow et Day, Tarone, Silcocks et al., Eayres et
Williams, Rogan et Gladen, Lang et Reiczigel : leurs formules ont été vérifiées
dans les paquets R ci-dessus ; celle de Lang et Reiczigel suit la correction
d'une coquille que signale asht. Pour Romeder et McWhinnie, la méthode a été
vérifiée dans le cours du CDC. Le
livre de Jewell et la variance de Sato sont cités d'après epiR.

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
- CDC, même cours, leçon 3,
  [section 3](https://archive.cdc.gov/www_cdc_gov/csels/dsepd/ss1978/lesson3/section3.html),
  tableaux 3.9 et 3.10.
- J. M. Bland, [notes de cours](https://www-users.york.ac.uk/~mb55/msc/applbio/week8/relodds_text.pdf),
  université d'York, 2006.
- C. J. Clopper et E. S. Pearson, Biometrika, 1934, 26:404-413,
  [doi:10.1093/biomet/26.4.404](https://doi.org/10.1093/biomet/26.4.404).
- G. Y. Zou et A. Donner, Stat Med, 2008, 27:1693-1702,
  [doi:10.1002/sim.3095](https://doi.org/10.1002/sim.3095).
- O. S. Miettinen, Am J Epidemiol, 1974, 99:325-332,
  [doi:10.1093/oxfordjournals.aje.a121617](https://doi.org/10.1093/oxfordjournals.aje.a121617).
- M. L. Levin, Acta Unio Int Contra Cancrum, 1953, 9:531-541 (PubMed
  13124110).
- J. A. Hanley, J Epidemiol Community Health, 2001, 55:508-514,
  [doi:10.1136/jech.55.7.508](https://doi.org/10.1136/jech.55.7.508).
- D. G. Altman, BMJ, 1998, 317:1309-1312,
  [doi:10.1136/bmj.317.7168.1309](https://doi.org/10.1136/bmj.317.7168.1309).
- N. P. Jewell, *Statistics for Epidemiology*, Chapman & Hall/CRC, 2004,
  p. 84-85 (cité par epiR).
- M. P. Fay et E. J. Feuer, Stat Med, 1997, 16:791-801 (PubMed 9131766).
- K. Ulm, Am J Epidemiol, 1990, 131:373-375,
  [doi:10.1093/oxfordjournals.aje.a115507](https://doi.org/10.1093/oxfordjournals.aje.a115507).
- Organisation mondiale de la santé, *Revised WHO standard population for
  calculating age-standardized rates*, WHO/HSA/DDA/GHE/2026.4, septembre 2026,
  [document](https://cdn.who.int/media/docs/default-source/gho-documents/global-health-estimates/ghe2023_who_standard_population.pdf).
- Organisation mondiale de la santé, *WHO methods and data sources for global
  burden of disease estimates 2000-2023*, GHE/2026.3, septembre 2026,
  [document](https://cdn.who.int/media/docs/default-source/gho-documents/global-health-estimates/ghe2023_daly_methods.pdf).
- O. B. Ahmad et al., *Age standardization of rates: a new WHO standard*, GPE
  Discussion Paper 31, OMS, 2001,
  [document](https://cdn.who.int/media/docs/default-source/gho-documents/global-health-estimates/gpe_discussion_paper_series_paper31_2001_age_standardization_rates.pdf).
- Eurostat, *Revision of the European Standard Population*, 2013,
  [KS-RA-13-028-EN](https://ec.europa.eu/eurostat/documents/3859598/5926869/KS-RA-13-028-EN.PDF).
- W. J. Rogan et B. Gladen, Am J Epidemiol, 1978, 107:71-76,
  [doi:10.1093/oxfordjournals.aje.a112510](https://doi.org/10.1093/oxfordjournals.aje.a112510).
- Z. Lang et J. Reiczigel, Prev Vet Med, 2014, 113:13-22,
  [doi:10.1016/j.prevetmed.2013.09.015](https://doi.org/10.1016/j.prevetmed.2013.09.015).
- J. M. Romeder et J. R. McWhinnie, Int J Epidemiol, 1977, 6:143-151,
  [doi:10.1093/ije/6.2.143](https://doi.org/10.1093/ije/6.2.143).
- N. Mantel et W. Haenszel, J Natl Cancer Inst, 1959, 22:719-748 (PubMed
  13655060).
- J. Robins, N. Breslow et S. Greenland, Biometrics, 1986, 42:311-323
  (PubMed 3741973).
- S. Greenland et J. M. Robins, Biometrics, 1985, 41:55-68 (PubMed 4005387).
- N. E. Breslow et N. E. Day, IARC Sci Publ, 1980, 32:5-338 (PubMed 7216345).
- R. E. Tarone, Biometrika, 1985, 72:91-95,
  [doi:10.1093/biomet/72.1.91](https://doi.org/10.1093/biomet/72.1.91).
- P. B. S. Silcocks, D. A. Jenner et R. Reza, J Epidemiol Community Health,
  2001, 55:38-43,
  [doi:10.1136/jech.55.1.38](https://doi.org/10.1136/jech.55.1.38).
- D. Eayres et E. S. Williams, J Epidemiol Community Health, 2004,
  58:243-249,
  [doi:10.1136/jech.2003.009654](https://doi.org/10.1136/jech.2003.009654).
- R Core Team, documentation de R 4.7.0 : `poisson.test`, `mantelhaen.test`,
  `UCBAdmissions`.
- Paquets R [epitools](https://cran.r-project.org/package=epitools),
  [asht](https://cran.r-project.org/package=asht),
  [epiR](https://cran.r-project.org/package=epiR) et
  [PHEindicatormethods](https://cran.r-project.org/package=PHEindicatormethods).
