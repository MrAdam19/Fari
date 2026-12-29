# Médecine en Fari

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.

Neuf fonctions : quatre de **physiologie** (pression moyenne, débit
cardiaque, potentiel de membrane, indice de masse corporelle) et cinq
d'**épidémiologie** (performance d'un test, valeurs prédictives,
prévalence, incidence, comparaison de risques).

Les programmes de [`exemples/medecine/`](exemples/medecine/) montrent tout
cela en action. **Toutes les données des exemples sont inventées**, sauf
celles reprises d'une publication, qui est alors citée.

- [Règles communes](#règles-communes)
- [Pression artérielle moyenne](#pression-artérielle-moyenne)
- [Débit cardiaque](#débit-cardiaque)
- [Potentiel de membrane](#potentiel-de-membrane)
- [Indice de masse corporelle](#indice-de-masse-corporelle)
- [Performance d'un test](#performance-dun-test)
- [Valeurs prédictives](#valeurs-prédictives)
- [Prévalence](#prévalence)
- [Incidence](#incidence)
- [Comparer des risques](#comparer-des-risques)
- [Unités de chaque argument](#unités-de-chaque-argument)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur.

## Règles communes

**Les unités sont obligatoires.** Une grandeur physique s'écrit avec son
unité ; Fari convertit, et refuse une valeur sans unité ou d'une autre
nature. Des bornes larges (voir le [tableau](#unités-de-chaque-argument))
attrapent les erreurs d'unité évidentes ; elles ne disent rien de l'état de
santé d'une personne.

```
dist imc(70 kg, 175 cm).chiffres(3)              # → 22.9 kg/m²
dist imc(70 kg, 175 m)                           # → ✦ 175 m hors des bornes (175 cm ?)
dist imc(70 kg, 1.75)                            # → ✦ la taille s'écrit avec son unité
dist imc(1.75 m, 70 kg)                          # → ✦ la masse attend une unité comme 70 kg
```

Pour une valeur calculée ou lue dans un fichier, multiplier par l'unité :
`x * 1 kg`.

**Les effectifs** (nombres de personnes ou de cas) sont des entiers, sans
unité, positifs ou nuls. **Les proportions** s'écrivent `0.9` ou `90 %` ;
`90` tout court est une erreur.

**Rien n'est corrigé en silence.** Fari n'ajoute jamais 0,5 aux cases à
zéro, comme le font certains logiciels :

- un groupe vide (dénominateur nul) est une **erreur** ;
- quand une partie seulement du résultat n'existe pas, elle vaut `nul`, et
  la liste `indefinis` dit pourquoi.

**Les intervalles de confiance** sont à 95 % ; un dernier argument change
le niveau : `{"niveau": 90 %}`. Un intervalle ne tient compte que du
hasard de l'échantillonnage, pas des erreurs de mesure ni d'un échantillon
mal choisi.

## Pression artérielle moyenne

`pression_moyenne(systolique, diastolique)`, dans l'unité de la systolique.

> Formule : PAM ≈ PAD + (PAS − PAD) / 3

```
dist pression_moyenne(120 mmHg, 80 mmHg).chiffres(3)   # → 93.3 mmHg
dist pression_moyenne(16 kPa, 80 mmHg).chiffres(3)     # → 12.4 kPa
dist pression_moyenne(80 mmHg, 120 mmHg)         # → ✦ la systolique s'écrit en premier
```

**Limites.** C'est une approximation, pas la moyenne mesurée sur la courbe
de pression. Elle vaut au repos : elle ne tient pas compte de la fréquence
cardiaque, et devient moins juste quand le cœur bat vite. Une étude avec
mesure directe a trouvé qu'elle sous-estime la moyenne, et propose 0,412 au
lieu de 1/3 (Meaney et al., 2000).

Source : OpenStax, *Anatomy and Physiology 2e*, 20.2.

## Débit cardiaque

`debit_cardiaque(fréquence, volume)`, en L/min : le volume de sang éjecté
par un ventricule en une minute.

> Formule : Q = fréquence cardiaque × volume d'éjection systolique

```
dist debit_cardiaque(75 min⁻¹, 70 mL)            # → 5.25 L/min
dist debit_cardiaque(75 min⁻¹, 70 L)             # → ✦ 70 L hors des bornes (70 mL ?)
```

**Limites.** Le volume éjecté doit être connu : c'est lui qui est difficile
à mesurer, et le calcul n'est pas plus précis que cette mesure. Le résultat
est une moyenne, supposée la même à chaque battement.

Source : OpenStax, *Anatomy and Physiology 2e*, 19.4.

## Potentiel de membrane

`potentiel_membrane(ions, {"temperature": 37 °C})`, en mV, dedans par
rapport à dehors. Pour chaque ion, K⁺, Na⁺ ou Cl⁻ : la concentration
`dehors`, la concentration `dedans` et la `permeabilite` (relative, ou en
cm/s pour tous). La température vaut 37 °C si elle n'est pas donnée.

> Formule (Goldman-Hodgkin-Katz) :
> V = (RT/F) · ln[(P_K·K_dehors + P_Na·Na_dehors + P_Cl·Cl_dedans) /
> (P_K·K_dedans + P_Na·Na_dedans + P_Cl·Cl_dehors)]

Avec un seul ion, la perméabilité se simplifie et c'est le potentiel
d'équilibre de Nernst :

```
dist potentiel_membrane({"K": {"dehors": 5 mM, "dedans": 140 mM}}).chiffres(3)   # → -89.1 mV
quet axone <- {"K": {"dehors": 10 mM, "dedans": 400 mM, "permeabilite": 1}, "Na": {"dehors": 460 mM, "dedans": 50 mM, "permeabilite": 0.03}, "Cl": {"dehors": 540 mM, "dedans": 40 mM, "permeabilite": 0.1}}
dist potentiel_membrane(axone).chiffres(3)       # → -74.7 mV
dist potentiel_membrane(axone, {"temperature": 20 °C}).chiffres(3)   # → -70.6 mV
dist potentiel_membrane({"Ca": {"dehors": 2 mM, "dedans": 0.0001 mM}})   # → ✦ K⁺, Na⁺ et Cl⁻ seulement
```

L'axone de calmar ci-dessus est l'exemple d'Ermentrout et Terman (2010),
qui trouvent −74 mV avec des constantes arrondies.

**Limites.** Valable en régime permanent (courant total nul), avec un champ
constant dans la membrane et des ions indépendants. Sous cette forme,
seulement pour des ions de charge +1 ou −1 : pas pour le calcium. Le rôle
direct de la pompe sodium-potassium n'est pas compté. Les perméabilités
changent selon la cellule et selon les sources (pour l'axone de calmar,
1 : 0,04 : 0,45 ou 1 : 0,03 : 0,1) : c'est à vous de les donner, Fari n'en
propose pas. Une concentration nulle qui rend le logarithme impossible est
une erreur.

Sources : Goldman, 1943 ; Hodgkin et Katz, 1949 ; Alvarez et Latorre,
2017 ; Ermentrout et Terman, 2010, chapitre 1.

## Indice de masse corporelle

`imc(masse, taille)`, en kg/m².

> Formule : IMC = masse / taille²

```
dist imc(70 kg, 1.75 m).chiffres(3)              # → 22.9 kg/m²
dist imc(154.3 lb, 5.74 ft).chiffres(3)          # → 22.9 kg/m²
dist imc(70.0 ± 0.5 kg, 1.75 ± 0.01 m)           # → (22.86 ± 0.31) kg/m²
```

**Limites.** L'IMC ne distingue pas le muscle de la graisse : il indique
assez mal la part de graisse du corps, et ne dit pas où elle se trouve
(Nuttall, 2015). Les repères publiés pour les adultes ne valent pas pour
les enfants, dont l'âge doit être pris en compte, ni pendant une grossesse.
Fari ne donne aucune catégorie.

Sources : OMS, *Obesity and overweight* (formule) ; Keys et al., 1972 (qui
lui donnent son nom ; l'idée est d'Adolphe Quetelet, au XIXᵉ siècle) ;
Nuttall, 2015 (limites).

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

**Limites.** Le résultat dépend de la qualité du test de référence et du
groupe étudié : le même test peut donner d'autres valeurs chez des
personnes plus ou moins gravement malades. La sensibilité n'est **pas** la
probabilité d'être malade quand le test est positif : voir ci-dessous.

Sources : Altman et Bland, BMJ, 1994, 308:1552 ; Wilson, 1927.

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
| `pression_moyenne` | systolique | pression : `mmHg`, `kPa`… | 5 à 600 mmHg |
| | diastolique | pression | 0 à 600 mmHg, pas plus que la systolique |
| `debit_cardiaque` | fréquence | par temps : `min⁻¹`, `Hz` | 1 à 600 min⁻¹ |
| | volume éjecté | volume : `mL`, `L`, `cm³` | 0.1 à 1000 mL |
| `potentiel_membrane` | `dehors`, `dedans` | concentration : `mM`, `mmol/L` | 0 à 10 000 mM |
| | `permeabilite` | aucune (relative), ou `cm/s` pour tous les ions | positive ou nulle |
| | `temperature` | `°C` ou `K` ; 37 °C sinon | −5 à 60 °C |
| `imc` | masse | masse : `kg`, `g`, `lb` | 0.1 à 1000 kg |
| | taille | longueur : `m`, `cm`, `ft` | 0.2 à 3 m |
| `performance_test` | `vp`, `fn`, `fp`, `vn` | aucune (effectifs entiers) | 0 à 10 milliards |
| `valeurs_predictives` | `sensibilite`, `specificite`, `prevalence` | aucune, ou `%` | 0 à 1 (0 à 100 %) |
| `prevalence` | cas, population | aucune (effectifs entiers) | cas ≤ population |
| `incidence` | cas | aucune (effectif entier) | 0 à 10 milliards |
| | personnes-temps | durée : `an`, `j`… | plus de 0 |
| `comparer_risques` | les quatre effectifs | aucune (effectifs entiers) | cas ≤ total |
| tous les intervalles | `niveau` | aucune, ou `%` ; 95 % sinon | entre 0 et 1, exclus |

Les bornes servent à attraper une erreur d'unité (`175 m`, `70 L`). Elles
sont volontairement larges : une valeur acceptée peut être impossible.

## Sources

Lus pour vérifier les formules : OpenStax, Ermentrout et Terman, OMS, CDC,
Bland, Wilson, Garwood, Fagerland et al. Quand ils donnent un exemple
chiffré, les tests de Fari le recalculent.

Pour les autres articles, seuls la référence et, quand il existe, le résumé
ont été vérifiés (dans PubMed le plus souvent), pas le texte complet. C'est
le cas de Newcombe (1998), de son erratum, de Katz et de Woolf : leurs
méthodes ont été vérifiées dans Fagerland et al., qui les décrivent et en
donnent un exemple.

- OpenStax, *Anatomy and Physiology 2e*,
  [19.4](https://openstax.org/books/anatomy-and-physiology-2e/pages/19-4-cardiac-physiology)
  (débit cardiaque) et 20.2 (pression moyenne).
- E. Meaney et al., Heart, 2000, 84:64,
  [doi:10.1136/heart.84.1.64](https://doi.org/10.1136/heart.84.1.64).
- D. E. Goldman, J Gen Physiol, 1943, 27:37-60,
  [doi:10.1085/jgp.27.1.37](https://doi.org/10.1085/jgp.27.1.37).
- A. L. Hodgkin et B. Katz, J Physiol, 1949, 108:37-77,
  [doi:10.1113/jphysiol.1949.sp004310](https://doi.org/10.1113/jphysiol.1949.sp004310).
- O. Alvarez et R. Latorre, J Gen Physiol, 2017, 149:911-920,
  [doi:10.1085/jgp.201711839](https://doi.org/10.1085/jgp.201711839).
- G. B. Ermentrout et D. H. Terman, *Mathematical Foundations of
  Neuroscience*, Springer, 2010, chapitre 1.
- A. Keys et al., J Chronic Dis, 1972, 25:329-343,
  [doi:10.1016/0021-9681(72)90027-6](https://doi.org/10.1016/0021-9681\(72\)90027-6).
- F. Q. Nuttall, Nutr Today, 2015, 50:117-128,
  [doi:10.1097/NT.0000000000000092](https://doi.org/10.1097/NT.0000000000000092).
- Organisation mondiale de la santé,
  [*Obesity and overweight*](https://www.who.int/news-room/fact-sheets/detail/obesity-and-overweight).
- D. G. Altman et J. M. Bland, BMJ, 1994, 308:1552,
  [doi:10.1136/bmj.308.6943.1552](https://doi.org/10.1136/bmj.308.6943.1552),
  et 309:102,
  [doi:10.1136/bmj.309.6947.102](https://doi.org/10.1136/bmj.309.6947.102).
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
