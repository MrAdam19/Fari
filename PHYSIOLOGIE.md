# Médecine en Fari : physiologie

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu cette page ni ses fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Trente fonctions : pression moyenne, débit cardiaque, potentiel de membrane,
indice de masse corporelle, la respiration, la circulation et les vaisseaux,
le rein et les liquides du corps, l'influx nerveux, l'énergie, le muscle et
l'œil. Les règles communes (unités, cases à zéro, intervalles) et les autres
pages sont dans [`MEDECINE.md`](MEDECINE.md).

- [Pression artérielle moyenne](#pression-artérielle-moyenne)
- [Débit cardiaque](#débit-cardiaque)
- [Potentiel de membrane](#potentiel-de-membrane)
- [Indice de masse corporelle](#indice-de-masse-corporelle)
- [Air alvéolaire](#air-alvéolaire)
- [Saturation en oxygène](#saturation-en-oxygène)
- [Contenu du sang en oxygène](#contenu-du-sang-en-oxygène)
- [Espace mort](#espace-mort)
- [Shunt pulmonaire](#shunt-pulmonaire)
- [Compliance](#compliance)
- [Éjection du cœur](#éjection-du-cœur)
- [Débit par la méthode de Fick](#débit-par-la-méthode-de-fick)
- [Résistance vasculaire](#résistance-vasculaire)
- [Tension de paroi](#tension-de-paroi)
- [Écoulement dans un vaisseau](#écoulement-dans-un-vaisseau)
- [Onde de pouls](#onde-de-pouls)
- [Clairance](#clairance)
- [Fraction de filtration](#fraction-de-filtration)
- [Réabsorption](#réabsorption)
- [Échanges à travers un capillaire](#échanges-à-travers-un-capillaire)
- [Pression osmotique](#pression-osmotique)
- [pH du sang](#ph-du-sang)
- [Influx nerveux](#influx-nerveux)
- [Constante d'espace](#constante-despace)
- [Quotient respiratoire](#quotient-respiratoire)
- [Dépense d'énergie](#dépense-dénergie)
- [Force d'un muscle](#force-dun-muscle)
- [Force et vitesse d'un muscle](#force-et-vitesse-dun-muscle)
- [Longueur des sarcomères](#longueur-des-sarcomères)
- [Œil réduit](#œil-réduit)
- [Unités de chaque argument](#unités-de-chaque-argument)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur. **Toutes les données sont inventées**, sauf celles reprises d'une
publication, qui est alors citée.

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

## Air alvéolaire

`air_alveolaire(pression_co2, options)` : la pression d'oxygène dans les
alvéoles, dans l'unité de la pression de CO₂ artérielle donnée.

> Formule complète : PAO₂ = FIO₂·(PB − PH₂O) − PaCO₂·[FIO₂ + (1 − FIO₂)/R]
>
> Formule simple : PAO₂ = FIO₂·(PB − PH₂O) − PaCO₂/R

| Option | Sens | Sinon |
|--------|------|-------|
| `fraction_oxygene` | FIO₂, part d'oxygène de l'air inspiré sec | 0.21 |
| `pression` | PB, pression atmosphérique | 760 mmHg |
| `vapeur` | PH₂O, vapeur d'eau dans les voies aériennes à 37 °C | 47 mmHg |
| `quotient` | R, CO₂ rendu pour un volume d'oxygène pris | 0.8 |
| `formule` | `"complete"` ou `"simple"` | `"complete"` |

```
dist air_alveolaire(40 mmHg).chiffres(4)         # → 101.8 mmHg
dist air_alveolaire(40 mmHg, {"formule": "simple"}).chiffres(4)   # → 99.73 mmHg
dist air_alveolaire(40 mmHg, {"pression": 500 mmHg}).chiffres(4)  # → 47.23 mmHg
dist (air_alveolaire(40 mmHg) - 90 mmHg).chiffres(3)   # → 11.8 mmHg
dist air_alveolaire(200 mmHg)                    # → ✦ pas assez d'oxygène
```

La quatrième ligne est la différence entre l'air alvéolaire et le sang
artériel, pour une pression artérielle d'oxygène de 90 mmHg.

**D'où vient la formule.** L'azote n'est ni pris ni rendu par le sang. Quand
R n'est pas égal à 1, le volume expiré diffère du volume inspiré, et l'azote
permet de le savoir : c'est le terme entre crochets. La formule simple, celle
de beaucoup de cours, l'oublie. Elle donne 2 mmHg de moins à l'air ambiant,
10 mmHg de moins avec de l'oxygène pur ; les deux sont égales si R = 1.

**Limites.** C'est la valeur moyenne d'un poumon idéal, en régime stable,
sans CO₂ dans l'air inspiré. La pression de CO₂ alvéolaire est supposée égale
à celle du sang artériel. R dépend de ce que le corps brûle (0,7 pour les
graisses, 1 pour les sucres) et 0,8 n'est qu'une moyenne.

Sources : Fenn, Rahn et Otis, 1946 ; Curran-Everett, 2006 ; Wang et al.,
2020 (le bilan de matière) ; Binks, 2022, chapitre 14 (formule simple).

## Saturation en oxygène

`saturation_oxygene(pression_o2, options)`, en % : la part de l'hémoglobine
qui porte de l'oxygène, selon la pression d'oxygène dans le sang.

> Formule : S = (P/P₅₀)ⁿ / [1 + (P/P₅₀)ⁿ], avec n = 2,82 − 1,20·10^(−P/29,25)
>
> P₅₀ = 26,8 mmHg × f(pH) × f(PCO₂) × f(2,3-DPG) × f(température)

| Option | Sens | Sinon | Une augmentation |
|--------|------|-------|------------------|
| `ph` | pH du plasma | 7.4 | augmente la saturation |
| `pression_co2` | pression de CO₂ | 40 mmHg | la diminue |
| `temperature` | température du sang | 37 °C | la diminue |
| `dpg` | 2,3-DPG dans les globules rouges | 4.65 mM | la diminue |

```
dist saturation_oxygene(100 mmHg).chiffres(3)    # → 97.6 %
dist saturation_oxygene(40 mmHg).chiffres(3)     # → 75.2 %
dist saturation_oxygene(26.8 mmHg).chiffres(3)   # → 50.0 %
dist saturation_oxygene(40 mmHg, {"ph": 7.2}).chiffres(3)   # → 66.7 %
dist saturation_oxygene(40 mmHg, {"temperature": 40 °C}).chiffres(3)   # → 66.0 %
dist saturation_oxygene(98 %)                    # → ✦ une pression est attendue
```

Les quatre facteurs sont des polynômes ajustés sur des mesures. Avec d,
l'écart à la valeur habituelle :

| Facteur | P₅₀ en mmHg, les trois autres étant habituels |
|---------|-----------------------------------------------|
| pH | 26,8 − 25,535 d + 10,646 d² − 1,764 d³, d = 0,795·(pH − 7,4) |
| PCO₂ | 26,8 + 0,1273 d + 0,0001083 d², d en mmHg |
| 2,3-DPG | 26,8 + 795,63 d − 19 660,89 d², d en mol/L |
| température | 26,8 + 1,435 d + 0,04163 d² + 0,000686 d³, d en °C |

**Limites.** C'est la courbe moyenne d'un sang humain adulte, pas celle
d'une personne. L'hémoglobine du fœtus, une hémoglobine modifiée ou le
monoxyde de carbone la changent, et Fari n'en tient pas compte. Comparée à
l'équation de Severinghaus (1979), autre référence, elle s'en écarte de
0,37 point au plus : les décimales au-delà ne veulent rien dire. Loin des
conditions habituelles, le modèle est moins sûr. Ce n'est pas la mesure
d'un oxymètre.

Sources : Dash, Korman et Bassingthwaighte, 2016 (équations 6, 9, 10 et 11,
tableau 1) ; Severinghaus, 1979 (contrôle) ; Collins et al., 2015.

## Contenu du sang en oxygène

`contenu_oxygene(hemoglobine, saturation, pression_o2, options)`, en mL
d'oxygène par dL de sang.

> Formule : C = Hb × 1,34 mL/g × S + 0,003 mL/(dL·mmHg) × PO₂

```
dist contenu_oxygene(15 g/dL, 98 %, 100 mmHg).chiffres(3)   # → 20.0 mL/dL
dist contenu_oxygene(15 g/dL, 75 %, 40 mmHg).chiffres(3)    # → 15.2 mL/dL
dist contenu_oxygene(15 g/dL, 0 %, 100 mmHg)     # → 0.3 mL/dL
quet s <- saturation_oxygene(60 mmHg)
dist contenu_oxygene(15 g/dL, s, 60 mmHg).chiffres(3)       # → 18.4 mL/dL
dist contenu_oxygene(150 g/dL, 98 %, 100 mmHg)   # → ✦ 150 g/L ?
```

La troisième ligne ne garde que l'oxygène dissous : presque tout est porté
par l'hémoglobine. Les options `pouvoir` (1.34 mL/g) et `solubilite`
(0.003 mL/dL/mmHg) changent les deux constantes.

**Limites.** Le pouvoir oxyphorique varie selon les sources : le calcul à
partir de la masse de l'hémoglobine donne 1,39 mL/g, et les mesures un peu
moins, parce qu'une partie de l'hémoglobine ne fixe pas l'oxygène. La
saturation à écrire est la part de toute l'hémoglobine. Le contenu ne dit
pas combien d'oxygène arrive aux organes : il faut aussi le débit du sang.

Source : Binks, 2022, chapitre 16. Le livre écrit l'hémoglobine en mg/dL :
c'est une faute, son calcul n'est juste qu'en g/dL.

## Espace mort

`espace_mort(volume_courant, pression_co2, pression_co2_expiree, options)` :
la part de chaque respiration qui ne sert pas aux échanges. La pression de
CO₂ expirée est celle de **tout** l'air expiré, mélangé.

> Formule (Bohr, modifiée par Enghoff) :
> VD/VT = (PaCO₂ − PĒCO₂) / PaCO₂
>
> Ventilation alvéolaire = fréquence × (VT − VD)

```
quet e <- espace_mort(500 mL, 40 mmHg, 28 mmHg, {"frequence": 10 min⁻¹})
dist e["fraction"].chiffres(3)                   # → 30.0 %
dist e["volume"]                                 # → 150 mL
dist e["ventilation_minute"]                     # → 5 L/min
dist e["ventilation_alveolaire"]                 # → 3.5 L/min
quet vite <- espace_mort(250 mL, 40 mmHg, 16 mmHg, {"frequence": 20 min⁻¹})
dist vite["ventilation_minute"]                  # → 5 L/min
dist vite["ventilation_alveolaire"]              # → 2 L/min
dist espace_mort(500 mL, 28 mmHg, 40 mmHg)       # → ✦ le sang artériel d'abord
```

Même ventilation par minute dans les deux cas, mais des respirations courtes
et rapides ventilent surtout l'espace mort. Sans `frequence`, seuls
`fraction` et `volume` sont donnés.

**Limites.** Bohr utilisait le CO₂ alvéolaire ; Enghoff l'a remplacé par
celui du sang artériel, plus facile à mesurer. Le résultat compte alors aussi
le sang qui passe sans rencontrer d'air, et surestime l'espace mort (Mosing
et al., 2018 ; Robertson, 2015). La pression de CO₂ en fin d'expiration n'est
pas celle de l'air expiré mélangé : elle donnerait un autre nombre.

Sources : Mosing et al., 2018 (les deux formules) ; Binks, 2022, chapitre 3
(équation 3.3 et exemple) ; Robertson, 2015.

## Shunt pulmonaire

`shunt_pulmonaire(capillaire, arteriel, veineux)`, en % : la part du sang
qui traverse les poumons sans rencontrer d'air. Les trois arguments sont des
contenus en oxygène : capillaire (sang qui a traversé des alvéoles
ventilées), artériel, veineux (mêlé).

> Formule : Qs/Qt = (Cc − Ca) / (Cc − Cv)

```
dist shunt_pulmonaire(20 mL/dL, 18 mL/dL, 14 mL/dL).chiffres(3)   # → 33.3 %
quet o2 <- air_alveolaire(40 mmHg)
quet cc <- contenu_oxygene(15 g/dL, saturation_oxygene(o2), o2)
quet ca <- contenu_oxygene(15 g/dL, 96 %, 85 mmHg)
quet cv <- contenu_oxygene(15 g/dL, 73 %, 39 mmHg)
dist shunt_pulmonaire(cc, ca, cv).chiffres(2)    # → 7.7 %
dist shunt_pulmonaire(18 mL/dL, 20 mL/dL, 14 mL/dL)   # → ✦ mauvais ordre
```

**Limites.** Le contenu capillaire ne se mesure pas : on le calcule, comme
ci-dessus, à partir de l'air alvéolaire. Le modèle sépare le poumon en deux,
des alvéoles parfaites et un passage sans air. Des alvéoles mal ventilées
comptent donc comme un shunt partiel (« mélange veineux »), sauf avec de
l'oxygène pur. Quand Cc et Ca sont proches, une petite erreur de mesure
change beaucoup le résultat.

Sources : Binks, 2022, chapitre 15 (formule et premier exemple) ; Riley et
Cournand, 1949 ; Petersson et Glenny, 2014.

## Compliance

`compliance(volume, pression)`, en mL/cmH2O : de combien de volume se gonfle
le poumon, ou tout le thorax, pour une différence de pression.

> Formule : C = ΔV / ΔP

```
dist compliance(0.5 L, 25 cmH2O - 5 cmH2O)       # → 25 mL/cmH2O
dist compliance(500 ± 10 mL, 20 ± 1 cmH2O)       # → (25.0 ± 1.3) mL/cmH2O
dist compliance(500 mL, 0.5 kPa).chiffres(3)     # → 98.1 mL/cmH2O
quet poumon <- compliance(500 mL, 2.5 cmH2O)
quet cage <- compliance(500 mL, 2.5 cmH2O)
dist poumon * cage / (poumon + cage)             # → 100 mL/cmH2O
```

Les trois dernières lignes montent en série le poumon et la cage thoracique,
qui se gonflent ensemble : C = C₁·C₂ / (C₁ + C₂), plus petite que chacune des
deux. L'unité `cmH2O` (centimètre d'eau) vaut 98,0665 Pa.

**Limites.** Les pressions doivent être mesurées quand l'air ne bouge pas ;
sinon, la résistance des voies aériennes s'ajoute. La courbe de volume et de
pression n'est pas une droite : la compliance dépend du volume de départ, et
du sens (gonfler ou dégonfler).

Source : Grinnan et Truwit, 2005 (formules et premier exemple).

## Éjection du cœur

`ejection_coeur(volume_rempli, volume_restant, options)` : ce qu'un
ventricule éjecte à chaque battement, à partir de son volume en fin de
remplissage (télédiastolique, VTD) et en fin de contraction
(télésystolique, VTS).

> Formules : volume éjecté = VTD − VTS ; fraction d'éjection = (VTD − VTS) / VTD

```
quet c <- ejection_coeur(120 mL, 50 mL, {"frequence": 75 min⁻¹})
dist c["volume"]                                 # → 70 mL
dist c["fraction"].chiffres(3)                   # → 58.3 %
dist c["debit"]                                  # → 5.25 L/min
dist ejection_coeur(120 ± 5 mL, 50 ± 5 mL)["fraction"]   # → (58.3 ± 4.5) %
dist ejection_coeur(50 mL, 120 mL)               # → ✦ le plus grand d'abord
```

Sans `frequence`, seuls `volume` et `fraction` sont donnés.

**Limites.** Les deux volumes viennent d'images du cœur ; l'avant-dernière
ligne montre ce que devient une erreur de 5 mL sur chacun. Si une valve
fuit, une partie du volume éjecté repart en arrière : le débit calculé est
plus grand que celui qui arrive aux organes. Une même fraction peut
correspondre à des volumes très différents.

Source : OpenStax, *Anatomy and Physiology 2e*, 19.4 (formules, volume
moyen de 70 mL et fraction moyenne de 58 %).

## Débit par la méthode de Fick

`debit_fick(consommation_o2, contenu_arteriel, contenu_veineux)`, en L/min.
L'oxygène pris par le corps en une minute, divisé par ce que chaque litre de
sang en a donné, dit combien de litres sont passés.

> Formule : Q = VO₂ / (CaO₂ − CvO₂)

```
dist debit_fick(250 mL/min, 20 mL/dL, 15 mL/dL)  # → 5 L/min
quet ca <- contenu_oxygene(15 g/dL, 98 %, 95 mmHg)
quet cv <- contenu_oxygene(15 g/dL, 73 %, 39 mmHg)
dist debit_fick(260 mL/min, ca, cv).chiffres(3)  # → 5.01 L/min
dist debit_fick(250 mL/min, 15 mL/dL, 20 mL/dL)  # → ✦ le sang artériel d'abord
```

**Limites.** Le corps doit être en régime stable, et le sang veineux bien
mélangé (pris dans l'artère pulmonaire). La consommation d'oxygène doit être
mesurée : chez des personnes atteintes d'insuffisance cardiaque, l'estimer
par une formule donnait souvent plus de 25 % d'erreur (Grafton et al.,
2020). Fari n'en propose donc aucune.

Sources : Sigurdsson et Lindberg, 2020 (formule) ; Grafton et al., 2020
(limites).

## Résistance vasculaire

`resistance_vasculaire(pression_entree, pression_sortie, debit)`, en
mmHg·min/L, l'« unité Wood ». Pour tout le corps : pression artérielle
moyenne et pression dans l'oreillette droite. Pour les poumons : pression
moyenne de l'artère pulmonaire et pression dans l'oreillette gauche.

> Formule : R = (P entrée − P sortie) / Q

```
dist resistance_vasculaire(93 mmHg, 3 mmHg, 5 L/min)       # → 18 mmHg·min/L
dist resistance_vasculaire(15 mmHg, 9 mmHg, 5 L/min)       # → 1.2 mmHg·min/L
quet r <- resistance_vasculaire(93 mmHg, 3 mmHg, 5 L/min)
dist (r en dyn·s·cm⁻⁵).chiffres(4)                # → 1440 dyn·s/cm⁵
dist resistance_vasculaire(3 mmHg, 93 mmHg, 5 L/min)       # → ✦ l'entrée d'abord
```

L'avant-dernière ligne donne le même résultat en dyn·s·cm⁻⁵, l'autre unité
courante : une unité Wood en vaut presque 80.

**Limites.** C'est la loi d'Ohm appliquée au sang. Elle suppose un débit
régulier et proportionnel à la différence de pression, ce que les vaisseaux
réels ne font pas : ils se dilatent et se recrutent quand la pression monte.
Pour les poumons, le sens même de ce nombre est discuté (Naeije, 2003).

Sources : OpenStax, *Anatomy and Physiology 2e*, 20.2 ; Naeije, 2003.

## Tension de paroi

`tension_paroi(pression, rayon, epaisseur, options)`, en kPa : la force par
surface que supporte la paroi du cœur ou d'un vaisseau (loi de Laplace). Le
rayon est celui du creux.

> Sphère (le cœur) : σ = P·r / [h·(2 + h/r)], ou P·r / (2h) si la paroi est
> mince
>
> Cylindre (un vaisseau) : σ = P·r / h

| Option | Valeurs | Sinon |
|--------|---------|-------|
| `forme` | `"sphere"` ou `"cylindre"` | `"sphere"` |
| `paroi` | `"epaisse"` ou `"mince"` (h négligeable devant r) | `"epaisse"` |

```
dist tension_paroi(120 mmHg, 25 mm, 10 mm).chiffres(3)     # → 16.7 kPa
dist tension_paroi(120 mmHg, 25 mm, 10 mm, {"paroi": "mince"}).chiffres(3)   # → 20.0 kPa
dist tension_paroi(120 mmHg, 35 mm, 10 mm).chiffres(3)     # → 24.5 kPa
dist tension_paroi(100 mmHg, 12.5 mm, 2 mm, {"forme": "cylindre"}).chiffres(3)   # → 83.3 kPa
dist tension_paroi(120 mmHg, 25 m, 10 mm)        # → ✦ 25 mm ?
```

À pression égale, un cœur plus large (troisième ligne) a une paroi plus
tendue. Les formules viennent de l'équilibre des forces : la pression sur le
creux, π·r², est tenue par l'anneau de paroi, π·[(r + h)² − r²]. Dans un
cylindre, l'équilibre donne P·r/h quelle que soit l'épaisseur : `paroi` n'y
change rien.

**Limites.** C'est une moyenne dans l'épaisseur, pour une forme parfaite. Le
cœur n'est ni une sphère ni un cylindre, et ses fibres ne tirent pas toutes
dans le même sens : comparée à un calcul détaillé sur des cœurs de mouton, la
formule pour paroi épaisse s'en approche plus que l'autre, mais reste loin de
la tension des fibres (Zhang et al., 2011).

Source : Zhang et al., 2011 (équations 2 et 3 ; leur équation 1 est imprimée
sans le « − r² » de l'anneau, et l'équation 2 est juste).

## Écoulement dans un vaisseau

`ecoulement_vaisseau(données)` : la loi de Poiseuille, dans un tube droit et
rigide. Donner deux des trois grandeurs `rayon` (ou `diametre`), `debit` et
`difference_pression` ; Fari calcule la troisième.

> Formule : Q = π·r⁴·ΔP / (8·µ·L), donc R = ΔP/Q = 8·µ·L / (π·r⁴)

| Donnée | Sens |
|--------|------|
| `longueur`, `viscosite` | obligatoires : L et µ |
| `masse_volumique` | ajoute `reynolds` (2·ρ·v·r/µ) et `longueur_entree`, la distance qu'il faut à l'écoulement pour s'établir |
| `frequence` | avec la masse volumique, ajoute `womersley`, r·√(2π·f·ρ/µ) : pour un débit qui bat |

Résultat : `rayon`, `debit`, `difference_pression`, `resistance`,
`vitesse_moyenne`, `vitesse_max` (au centre, le double), `cisaillement` (le
frottement du sang sur la paroi, 4·µ·Q/(π·r³)), `taux_cisaillement` et
`remarques`, la liste des raisons de se méfier du calcul.

```
quet r <- ecoulement_vaisseau({"rayon": 3 mm, "longueur": 10 cm, "viscosite": 3.5 mPa·s, "debit": 300 mL/min})
dist r["difference_pression"]                    # → 0.4127 mmHg
dist r["vitesse_moyenne"]                        # → 17.68 cm/s
dist r["cisaillement"]                           # → 0.8252 Pa
dist ecoulement_vaisseau({"rayon": 1.5 mm, "longueur": 10 cm, "viscosite": 3.5 mPa·s, "debit": 300 mL/min})["difference_pression"]   # → 6.603 mmHg
dist ecoulement_vaisseau({"longueur": 10 cm, "viscosite": 3.5 mPa·s, "debit": 300 mL/min, "difference_pression": 1 mmHg})["rayon"]   # → 2.404 mm
dist ecoulement_vaisseau({"rayon": 3 m, "longueur": 10 cm, "viscosite": 3.5 mPa·s, "debit": 300 mL/min})   # → ✦ 3 mm ?
```

Un rayon deux fois plus petit demande une pression seize fois plus grande
(quatrième ligne) : c'est par leur rayon que les petits vaisseaux règlent la
circulation.

**Limites.** Aucun vaisseau ne remplit toutes les conditions. Dans les
grosses artères, le débit bat et n'a pas la place de s'établir ; dans les plus
petites (moins de 0.5 mm de rayon), ou quand le sang coule lentement (moins de
100 s⁻¹ à la paroi), sa viscosité change ; et tous les vaisseaux se déforment.
Au-dessus d'un nombre de Reynolds de 2000, l'écoulement devient instable, puis
turbulent. `remarques` dit lesquelles de ces limites sont franchies, sauf la
déformation, que Fari ne peut pas voir.

Sources : OpenStax, *College Physics*, 12.4 et 12.5 ; Mark, cours HST.542J du
MIT (conditions, longueur d'entrée).

## Onde de pouls

`onde_pouls(données)` : la vitesse à laquelle la poussée du cœur court le long
d'une artère, bien plus vite que le sang lui-même. Donner une seule des trois
grandeurs `module`, `distensibilite` ou `vitesse`.

> Bramwell et Hill : c = 1 / √(ρ·D), où D = (dA/dP) / A est la
> distensibilité : la part dont la section A grandit par unité de pression
>
> Moens et Korteweg, pour une paroi mince : D = 2·r / (E·h), donc
> c = √[E·h / (2·ρ·r)]

| Donnée | Sens | Sinon |
|--------|------|-------|
| `epaisseur`, `rayon` (ou `diametre`) | h et r, la paroi et le creux | obligatoires avec `module` ; avec les deux autres, donnent `module` en plus |
| `masse_volumique` | ρ, celle du sang | 1050 kg/m³ |
| `poisson` | coefficient de Poisson ν d'une paroi retenue dans sa longueur : E devient E/(1 − ν²) | 0 : la formule simple |

```
dist onde_pouls({"module": 0.5 MPa, "epaisseur": 1 mm, "rayon": 10 mm})["vitesse"]   # → 4.880 m/s
dist onde_pouls({"module": 0.5 MPa, "epaisseur": 1 mm, "rayon": 10 mm, "poisson": 0.5})["vitesse"]   # → 5.634 m/s
dist onde_pouls({"distensibilite": 0.003 mmHg⁻¹})["vitesse"]   # → 6.506 m/s
dist onde_pouls({"vitesse": 50 cm / 80 ms})["distensibilite"]   # → 0.02438 kPa⁻¹
dist onde_pouls({"vitesse": 6 m/s, "epaisseur": 1 mm, "rayon": 10 mm})["module"]   # → 0.7560 MPa
dist onde_pouls({"module": 0.5 MPa})             # → ✦ épaisseur ?
```

La quatrième ligne part d'une mesure : l'onde parcourt 50 cm en 80 ms.

**Limites.** Les formules supposent un sang sans frottement, une paroi mince
(l'erreur est de l'ordre de h/r) et un module fixe, alors qu'une vraie artère
devient plus raide quand la pression monte. Mesurée entre deux points, la
vitesse est une moyenne sur des artères différentes. Dans l'aorte de 17
personnes, la vitesse calculée d'après la distensibilité était en moyenne
0.6 m/s plus basse que la vitesse mesurée (Westenberg et al., 2012). Fari ne
dit pas si une artère est « raide ».

Sources : Parker, 2021 ; Painter, 2008 ; Mark, cours HST.542J du MIT
(tableau 5) ; OpenStax, *College Physics*, 11.2 (masse volumique du sang).

## Clairance

`clairance(concentration_urine, debit_urine, concentration_plasma)`, en
mL/min : le volume de plasma que les reins débarrassent d'une substance
chaque minute.

> Formule : C = U·V / P

```
dist clairance(42 mM, 15 mL/min, 5 mM)           # → 126 mL/min
dist clairance(10 mg/mL, 3 mL/min, 25 mg/dL)     # → 120 mL/min
dist clairance(42 ± 1 mM, 15 mL/min, 5.0 ± 0.1 mM)   # → (126.0 ± 3.9) mL/min
dist clairance(42 mM, 15 mL/min, 5 mg/mL)        # → ✦ deux natures différentes
```

Pour une substance seulement filtrée, comme l'inuline, la clairance est le
débit de filtration des reins. Plus petite, la substance est réabsorbée ;
plus grande, elle est sécrétée.

**Limites.** La formule suppose un régime stable et une urine recueillie en
entier pendant la durée comptée. Fari calcule une clairance **mesurée** : il
n'estime pas la fonction des reins à partir d'une prise de sang.

Source : Robson, *Evaluating Renal Function in Humans*. Son premier exemple
imprime les deux concentrations à l'envers (5 × 15 / 42 donne 1.8, pas 126) ;
la première ligne ci-dessus les remet en ordre.

## Fraction de filtration

`fraction_filtration(debit_filtration, debit_plasma, options)` : la part du
plasma arrivant aux reins qui est filtrée. Avec l'option `hematocrite`, le
second débit est celui du **sang**.

> Formules : fraction = débit de filtration / débit de plasma ; plasma =
> sang × (1 − hématocrite)

```
dist fraction_filtration(125 mL/min, 660 mL/min).chiffres(3)   # → 18.9 %
dist fraction_filtration(110 mL/min, 1050 mL/min, {"hematocrite": 45 %}).chiffres(3)   # → 19.0 %
dist fraction_filtration(125 mL/min, 1200 mL/min, {"hematocrite": 45})   # → ✦ 45 % ?
```

**Limites.** Le débit de plasma se mesure d'habitude par la clairance d'une
substance presque toute éliminée en un passage ; « presque » le sous-estime
un peu, et la fraction calculée est alors un peu trop grande.

Source : OpenStax, *Anatomy and Physiology 2e*, 25.5 (deuxième ligne).

## Réabsorption

`reabsorption_renale(debit_filtration, concentration_plasma,
concentration_urine, debit_urine)` : ce que deviennent, chaque minute, les
quantités filtrées d'une substance.

> Formules : filtré = P·DFG ; excrété = U·V ; réabsorbé = filtré − excrété

```
quet na <- reabsorption_renale(120.5 mL/min, 139 mM, 13.8 mM, 12.5 mL/min)
dist na["filtre"]                                # → 16.7495 mmol/min
dist na["excrete"]                               # → 0.1725 mmol/min
dist na["reabsorbe"]                             # → 16.577 mmol/min
dist na["fraction_excretee"]                     # → 1.030 %
dist na["fraction_reabsorbee"]                   # → 98.97 %
dist na["sens"]                                  # → réabsorption
dist reabsorption_renale(120 mL/min, 1 mM, 200 mM, 1 mL/min)["sens"]   # → sécrétion
```

Si l'urine emporte plus que ce qui a été filtré, `reabsorbe` est négatif et
`sens` vaut `"sécrétion"` : le tube en a ajouté.

**Limites.** C'est un bilan : une substance à la fois réabsorbée et sécrétée
n'en montre que la différence. La formule suppose aussi que la substance
passe librement le filtre ; une partie liée aux protéines ne le fait pas.

Source : Robson, *Evaluating Renal Function in Humans* (formules, et cet
exemple pour le sodium).

## Échanges à travers un capillaire

`echange_capillaire(pression_capillaire, pression_tissu,
oncotique_capillaire, oncotique_tissu, options)` : la pression qui pousse
l'eau hors du capillaire (positive) ou l'y ramène (négative).

> Formule : pression nette = (Pc − Pt) − σ·(πc − πt) ; débit = Kf × pression
> nette

| Option | Sens | Sinon |
|--------|------|-------|
| `reflexion` | σ, de 0 (la paroi laisse passer les protéines) à 1 (elle les arrête toutes) | 1 |
| `coefficient` | Kf, débit par unité de pression ; ajoute `debit` | pas de débit |

```
dist echange_capillaire(35 mmHg, 0 mmHg, 25 mmHg, 0 mmHg)["pression_nette"]   # → 10 mmHg
dist echange_capillaire(18 mmHg, 0 mmHg, 25 mmHg, 0 mmHg)["pression_nette"]   # → -7 mmHg
dist echange_capillaire(55 mmHg, 15 mmHg, 30 mmHg, 0 mmHg)["pression_nette"]  # → 10 mmHg
quet e <- echange_capillaire(25 mmHg, -3 mmHg, 28 mmHg, 8 mmHg, {"reflexion": 0.9, "coefficient": 0.01 mL/min/mmHg})
dist e["debit"]                                  # → 0.1 mL/min
```

Les deux premières lignes sont les deux bouts d'un capillaire, la troisième
le filtre d'un rein.

**Limites, importantes ici.** Beaucoup de manuels disent, d'après la deuxième
ligne, que l'eau revient dans le capillaire par son bout veineux. Dans la
plupart des tissus, ce retour ne dure pas : la pression oncotique qui compte
est celle du liquide juste sous le glycocalyx, la couche qui tapisse la
paroi, et elle s'ajuste jusqu'à ce que la filtration reprenne doucement. Le
liquide filtré repart surtout par la lymphe (Levick et Michel, 2010). Le rein
et l'intestin, eux, réabsorbent vraiment. La formule reste juste pour un
instant donné ; `oncotique_tissu` doit être la valeur sous le glycocalyx, pas
celle du tissu entier.

Sources : Starling, 1896 ; Levick et Michel, 2010 ; OpenStax, *Anatomy and
Physiology 2e*, 20.3 et 25.5 (exemples).

## Pression osmotique

`pression_osmotique(concentration, options)`, en mmHg, pour une substance
dissoute.

> Formule de van 't Hoff : Π = φ·n·c·R·T

| Option | Sens | Sinon |
|--------|------|-------|
| `temperature` | température de la solution | 37 °C |
| `particules` | n, nombre de morceaux par molécule (2 pour NaCl) | 1 |
| `coefficient` | φ, coefficient osmotique, l'écart au cas idéal | 1 |

```
dist (pression_osmotique(0.30 M) en atm).chiffres(2)       # → 7.6 atm
dist pression_osmotique(1 mM).chiffres(4)        # → 19.34 mmHg
dist pression_osmotique(154 mM, {"particules": 2, "coefficient": 0.93}).chiffres(4)   # → 5540 mmHg
```

`pression_osmotique({"albumine": …, "globulines": …})` donne la pression des
protéines du plasma, dite oncotique. Elles sont loin du cas idéal : leur
formule est ajustée sur des mesures.

> Nitta et al. (1981) : Π = (A/c)·(2.8c + 0.18c² + 0.012c³) +
> (G/c)·(0.9c + 0.12c² + 0.004c³), en mmHg, avec A et G en g/dL et c = A + G

```
dist pression_osmotique({"albumine": 4.5 g/dL, "globulines": 2.5 g/dL}).chiffres(3)   # → 25.8 mmHg
dist pression_osmotique({"albumine": 45 g/dL})   # → ✦ 45 g/L ?
```

**Limites.** Van 't Hoff vaut pour une solution diluée. Une pression
osmotique ne se voit qu'à travers une paroi qui arrête la substance : le sel
traverse la paroi des capillaires, et seules les protéines y comptent
vraiment. La formule de Nitta vaut pour du plasma humain ; elle ne prend ni
température ni nombre de particules.

Sources : OpenStax, *Chemistry 2e*, 11.4 (formule et premier exemple) ;
Nitta et al., 1981.

## pH du sang

`ph_sang(bicarbonate, pression_co2, options)` : l'équation de
Henderson-Hasselbalch, un nombre sans unité.

> Formule : pH = pK + log₁₀(HCO₃⁻ / (s·PCO₂)), avec pK = 6.1 et
> s = 0.03 mM/mmHg

```
dist arrondir(ph_sang(24 mM, 40 mmHg), 2)        # → 7.4
dist arrondir(ph_sang(24 mM, 50 mmHg), 2)        # → 7.3
dist arrondir(ph_sang(30 mM, 50 mmHg), 2)        # → 7.4
dist ph_sang(24 ± 1 mM, 40 ± 2 mmHg)             # → 7.401 ± 0.028
dist ph_sang(24 M, 40 mmHg)                      # → ✦ 24 mM ?
```

Seul le rapport compte : en deuxième ligne le CO₂ monte et le pH baisse ; en
troisième, le bicarbonate monte aussi et le pH revient.

Les options `pk` et `solubilite` changent les deux constantes, qui dépendent
un peu de la température et du sang. Ne pas confondre avec `ph()` de la
chimie, qui travaille dans l'eau pure à 25 °C.

**Limites.** Le calcul relie trois valeurs entre elles ; il ne dit pas
pourquoi l'une a changé, et Fari ne nomme aucun trouble.

Source : Binks, *Pulmonary Physiology*, chapitre 12 (formule, constantes et
trois premiers exemples).

## Influx nerveux

`influx_nerveux(options)` : le modèle de Hodgkin et Huxley (1952), qui
calcule l'influx de l'axone géant de calmar à partir de ses canaux à sodium
et à potassium.

> Formule : C·dV/dt = I − gNa·m³·h·(V − ENa) − gK·n⁴·(V − EK) − gF·(V − EF)
>
> Chaque porte x (m, h ou n) suit dx/dt = αx(V)·(1 − x) − βx(V)·x. Les α et
> β sont ceux de l'article ; ils triplent tous les 10 °C.

Il faut au moins `depolarisation` ou `courant`.

| Option | Sens | Sinon |
|--------|------|-------|
| `depolarisation` | écart au repos à l'instant 0 | 0 mV |
| `courant` | courant envoyé, par surface de membrane | 0 µA/cm² |
| `debut`, `duree_courant` | quand le courant commence, et combien de temps il dure | 0 ms, toute la durée |
| `duree` | durée calculée | 20 ms |
| `temperature` | température | 6.3 °C, celle de l'article |
| `points` | nombre d'intervalles dans les courbes | 400 |
| `conductance_sodium`, `conductance_potassium`, `conductance_fuite` | gNa, gK, gF | 120, 36 et 0.3 mS/cm² |

Résultat : les listes `temps`, `potentiel`, `m`, `h` et `n`, le nombre
d'influx (`influx`), le plus haut potentiel (`sommet`) et son moment
(`instant_sommet`).

```
dist influx_nerveux({"depolarisation": 6 mV, "temperature": 6 °C})["influx"]   # → 0
quet r <- influx_nerveux({"depolarisation": 7 mV, "temperature": 6 °C})
dist r["influx"]                                 # → 1
dist r["sommet"].chiffres(3)                     # → 37.3 mV
dist influx_nerveux({"courant": 10 µA/cm², "duree": 100 ms})["influx"]   # → 7
dist influx_nerveux({"depolarisation": 15 mV, "conductance_sodium": 0 mS/cm²})["influx"]   # → 0
dist influx_nerveux({"depolarisation": 15 V})    # → ✦ 15 mV ?
```

C'est tout ou rien : 6 mV ne déclenchent rien, 7 mV déclenchent un influx
entier, comme dans la figure 12 de l'article. Sans canaux à sodium, plus
d'influx. `tracer(r["temps"], r["potentiel"])` le dessine.

**Limites.** Le modèle décrit un axone de calmar, avec un potentiel égal
partout le long de la fibre : l'influx ne s'y déplace pas. Les neurones
humains ont d'autres canaux et d'autres valeurs. L'article compte les
potentiels à partir du repos ; Fari place ce repos à −65 mV. Un influx est
compté quand le potentiel monte encore à plus de 50 mV au-dessus du repos.

Source : Hodgkin et Huxley, 1952 (équations 7, 12, 13, 15, 16, 20, 21, 23,
24 et 26, et table 3).

## Constante d'espace

`constante_espace(diametre, resistance_membrane, resistivite_interieure)`, en
mm : la distance au bout de laquelle un signal qui s'étale le long d'une fibre,
sans influx, tombe à 37 % (1/e).

> Formule : λ = √[d·Rm / (4·Ri)]

```
dist constante_espace(2 µm, 30 kΩ·cm², 100 Ω·cm).chiffres(3)   # → 1.22 mm
dist constante_espace(8 µm, 30 kΩ·cm², 100 Ω·cm).chiffres(3)   # → 2.45 mm
dist constante_espace(2 m, 30 kΩ·cm², 100 Ω·cm)  # → ✦ 2 µm ?
```

À une distance x, il reste e^(−x/λ) du signal. Une fibre quatre fois plus
grosse porte deux fois plus loin.

**Limites.** La formule vaut pour un courant constant, dans un long cylindre
régulier dont la membrane garde la même résistance, et néglige la résistance
du liquide autour. Une vraie fibre se ramifie, et ses canaux s'ouvrent.

Source : Gerstner et al., *Neuronal Dynamics*, 3.2 (première ligne : 1 µm de
rayon).

## Quotient respiratoire

`quotient_respiratoire(oxygene_consomme, co2_produit)` : un nombre sans unité.
Les deux valeurs sont deux débits, deux volumes ou deux quantités.

> Formule : QR = CO₂ produit / O₂ consommé

```
dist quotient_respiratoire(6 mol, 6 mol)         # → 1.0
dist arrondir(quotient_respiratoire(23 mol, 16 mol), 3)   # → 0.696
dist quotient_respiratoire(250 mL/min, 200 mL/min)   # → 0.8
```

Les deux premières lignes suivent les équations chimiques : brûler du glucose
prend 6 O₂ et rend 6 CO₂ ; une graisse, l'acide palmitique, prend 23 O₂ et
rend 16 CO₂. Un mélange des deux se place entre 0.7 et 1.

**Limites.** Mesuré à la bouche, ce rapport n'est celui des cellules qu'en
régime stable : respirer plus fort chasse du CO₂ sans en produire.

Source : Mtaweh et al., 2018.

## Dépense d'énergie

`depense_energie(oxygene_consomme, co2_produit, {"azote": …})`, en kcal par
jour, d'après les gaz respirés.

> Formule de Weir : E = 3.941·VO₂ + 1.106·VCO₂ − 2.17·N, en kcal, avec les
> volumes en litres et l'azote de l'urine en grammes, sur la même durée

```
dist depense_energie(0.49 L/min, 0.35 L/min).chiffres(4)   # → 3338 kcal/j
dist depense_energie(360 L/j, 288 L/j, {"azote": 12 g/j}).chiffres(4)   # → 1711 kcal/j
dist (depense_energie(250 mL/min, 200 mL/min) en W).chiffres(3)   # → 84.1 W
dist depense_energie(250 L/min, 200 L/min)       # → ✦ 250 mL/min ?
```

Sans `azote`, le dernier terme est laissé de côté : ici, 26 kcal sur 1737.

**Limites.** Les volumes doivent être ramenés aux conditions normales (0 °C,
1 atm, gaz sec). C'est une mesure du moment, pas un besoin en nourriture.
Mtaweh et al. impriment la formule avec des volumes par minute et l'azote par
jour ; les trois doivent porter sur la même durée, et Fari s'en charge.

Sources : Weir, 1949 ; Mtaweh et al., 2018 (formule ; leur exemple de la
première ligne donne 3336, avec des volumes arrondis) ; Mehta et al., 2015
(5.534 kcal par litre de CO₂ à un quotient de 0.89, que la formule redonne).

## Force d'un muscle

`force_muscle(données)` : la force d'un muscle d'après sa section
physiologique, celle de toutes ses fibres mises côte à côte.

> Formules : S = m·cos θ / (ρ·Lf) ; F = S·σ

| Donnée | Sens | Sinon |
|--------|------|-------|
| `masse`, `longueur_fibres` | m et Lf | obligatoires, ou `section` à leur place |
| `angle` | θ, entre les fibres et le tendon | 0° : fibres droites |
| `masse_volumique` | ρ | 1.0597 g/cm³ : muscle frais |
| `tension` | σ, la force par surface | elle, ou `force` pour la calculer |

```
quet muscle <- {"masse": 150 g, "longueur_fibres": 10 cm, "angle": 15°, "tension": 22.5 N/cm²}
dist force_muscle(muscle)["section"]             # → 13.67 cm²
dist force_muscle(muscle)["force"]               # → 307.6 N
dist force_muscle({"masse": 150 g, "longueur_fibres": 5 cm, "angle": 15°, "tension": 22.5 N/cm²})["force"]   # → 615.3 N
dist force_muscle({"section": 20 cm², "force": 500 N})["tension"]   # → 25.00 N/cm²
dist force_muscle({"masse": 150 g, "longueur_fibres": 10 cm, "angle": 15})   # → ✦ 15° ?
```

À masse égale, des fibres deux fois plus courtes sont deux fois plus
nombreuses : la force double (quatrième ligne), mais le muscle se raccourcit
deux fois moins.

**Limites.** Pour les muscles de la patte du cobaye, 22.5 N/cm² donnait de
bonnes prévisions, mais 15.4 pour un muscle lent (Powell et al., 1984) : cette
valeur dépend du muscle et de la façon de mesurer, et Fari n'en suppose
aucune. La masse volumique de 1.0597 vient de muscles frais de lapin et de
chien ; un muscle conservé dans le formol à 4 % en fait 1.112 (Ward et Lieber,
2005). Le cosinus est déjà dans la section : ne pas l'appliquer une deuxième
fois. La force suppose un muscle qui ne bouge pas, à sa meilleure longueur.

Sources : Powell et al., 1984 ; Ward et Lieber, 2005 ; Ward et al., 2005
(formule).

## Force et vitesse d'un muscle

`force_vitesse_muscle(muscle, valeur)` : l'équation de Hill. Plus la charge
est lourde, plus le muscle se raccourcit lentement. `valeur` est une vitesse
(la force est calculée) ou une force (la vitesse est calculée) ; sans elle,
Fari rend seulement ce qui décrit le muscle.

> Formule : (F + a)·(V + b) = (F₀ + a)·b, avec a = K·F₀ et b = K·Vmax

Le muscle se décrit par `force_max` (F₀, sans bouger), `vitesse_max` (Vmax, à
vide) et `courbure` (K) ; ou par `force_max`, `a` et `b`.

```
quet muscle <- {"force_max": 1000 N, "vitesse_max": 2 m/s, "courbure": 0.25}
dist force_vitesse_muscle(muscle, 0.5 m/s)["force"]   # → 375.0 N
dist force_vitesse_muscle(muscle, 300 N)["vitesse"]   # → 0.6364 m/s
dist force_vitesse_muscle(muscle, 300 N)["puissance"]   # → 190.9 W
dist force_vitesse_muscle(muscle)["puissance_max"]   # → 191.0 W
dist force_vitesse_muscle(muscle)["force_optimale"]   # → 309.0 N
dist force_vitesse_muscle(muscle, 1200 N)        # → ✦ plus que la force maximale
```

La puissance, force fois vitesse, est nulle aux deux bouts : sans bouger, et à
vide. Elle est la plus grande vers 30 % de la force maximale, là où la force
et la vitesse sont toutes deux à la fraction √(K² + K) − K de leur maximum :
c'est pourquoi un vélo a des vitesses.

**Limites.** La formule vient de mesures, pas d'une théorie. Elle est fidèle
entre 5 et 80 % de la force maximale ; en dehors, `remarques` le signale. Elle
vaut pour un muscle pleinement activé, à sa meilleure longueur, qui se
raccourcit : pas pour un muscle étiré par une charge plus lourde que F₀.

Source : Seow, 2013 (formule, domaine de validité et courbe de Hill, 1938,
que les tests recalculent).

## Longueur des sarcomères

`tension_sarcomere(longueur, filaments)` : la part de sa tension maximale
qu'un sarcomère peut donner à cette longueur, d'après le chevauchement de ses
filaments.

> Formule, au-delà du plateau : (A + 2·I − S) / (A − H)
>
> S : longueur du sarcomère ; A : `filament_epais` ; I : `filament_fin`,
> compté depuis la ligne Z ; H : `zone_nue`, le milieu du filament épais, qui
> n'a pas de têtes pour tirer

Résultat : `tension`, `chevauchement` (de chaque côté), `plateau` (les
longueurs où toutes les têtes servent : de 2·I à 2·I + H),
`longueur_sans_tension` (A + 2·I) et `indefinis`.

```
quet grenouille <- {"filament_epais": 1.6 µm, "filament_fin": 1.025 µm, "zone_nue": 0.15 µm}
dist tension_sarcomere(2.4 µm, grenouille)["plateau"]   # → [2.05 µm, 2.2 µm]
dist tension_sarcomere(2.4 µm, grenouille)["tension"]   # → 86.21 %
dist tension_sarcomere(3.5 µm, grenouille)["tension"]   # → 10.34 %
dist tension_sarcomere(3.8 µm, grenouille)["tension"]   # → 0.000 %
dist tension_sarcomere(1.8 µm, grenouille)["tension"]   # → nul
dist tension_sarcomere(2.4 mm, grenouille)       # → ✦ 2.4 µm ?
```

Les dimensions sont à donner : elles ne sont pas les mêmes partout. Celles de
l'exemple redonnent le plateau mesuré par Gordon et al. (1966) sur des fibres
de grenouille, de 2.05 à 2.2 µm. Dans deux muscles humains, le filament fin
allait de 1.19 à 1.37 µm (Gokhin et al., 2012).

**Limites.** Plus court que le plateau, les filaments fins se croisent et
gênent la traction : la tension baisse, mais ce calcul ne dit pas de combien,
et rend `nul`. Un muscle entier résiste aussi quand on l'étire, même au repos ;
cette tension-là n'est pas comptée.

Sources : Gordon, Huxley et Julian, 1966 ; Gokhin et al., 2012.

## Œil réduit

`oeil_reduit(distance, options)` : l'œil ramené à une seule surface courbe
devant un milieu transparent. Il montre où l'image se forme, sa taille et son
flou. `distance` est celle de l'objet, ou `"infini"`.

> Accommodation requise : A = n/L + 1/d − P
>
> Image d'un objet de taille h : h·L / (n·d)
>
> Tache de flou, pour une pupille p et un défaut Δ (en dioptries) : p·Δ·L/n ;
> vue de l'œil, un angle de p·Δ radians

| Option | Sens | Sinon |
|--------|------|-------|
| `puissance` | P, au repos | 60 δ |
| `indice` | n, dans l'œil | 4/3 |
| `longueur` | L, de la surface à la rétine | n/P : au repos, net à l'infini |
| `taille` ou `angle` | de l'objet : ajoute `image` | |
| `pupille` | son diamètre : ajoute `tache` et `angle_tache` | |
| `accommodation` | dioptries ajoutées par l'œil | 0 δ |

Résultat : `puissance`, `longueur`, `rayon_courbure` (de la surface),
`point_eloigne` (le plus loin que l'œil voit net), `accommodation_requise`,
`defaut` (requise moins ajoutée), `indefinis`, `remarques`.

```
quet r <- oeil_reduit(25 cm, {"taille": 5 mm, "pupille": 4 mm})
dist r["longueur"]                               # → 22.22 mm
dist r["image"]                                  # → 333.3 µm
dist r["accommodation_requise"]                  # → 4.000 δ
dist r["tache"]                                  # → 266.7 µm
dist oeil_reduit(25 cm, {"pupille": 4 mm, "accommodation": 4 δ})["tache"]   # → 0.000 µm
dist oeil_reduit("infini", {"longueur": 24 mm})["point_eloigne"]   # → 22.50 cm
dist oeil_reduit("infini", {"angle": 1 arcmin})["image"]   # → 4.848 µm
dist oeil_reduit(25 cm, {"longueur": 24 cm})     # → ✦ 24 mm ?
```

Un œil un peu plus long que n/P (sixième ligne) forme l'image des objets
lointains devant sa rétine, et accommoder l'en éloigne encore ; un œil plus
court la formerait derrière, et doit accommoder même pour voir au loin.

**Limites.** Un vrai œil a quatre surfaces, un cristallin d'indice variable et
des défauts optiques. Le calcul vaut près de l'axe et néglige la diffraction :
une tache nulle ne veut pas dire une vue parfaite. **Il ne sert ni à mesurer
une vue ni à choisir des lunettes** : Fari ne calcule aucun verre et ne prédit
aucune acuité.

Sources : Greivenkamp, cours OPTI-502 de l'université d'Arizona (modèle, avec
60 δ et des nombres voisins) ; OpenStax, *College Physics*, 26.1 ;
Strasburger et al., 2018 (tache de flou).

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
| `air_alveolaire` | pression de CO₂ | pression : `mmHg`, `kPa` | 1 à 250 mmHg |
| | `fraction_oxygene` | aucune, ou `%` | 0 à 1 |
| | `pression` | pression | 50 à 3000 mmHg |
| | `vapeur` | pression | 0 à 100 mmHg, moins que l'atmosphère |
| | `quotient` | aucune | 0.3 à 3 |
| `saturation_oxygene` | pression d'oxygène | pression | 0 à 800 mmHg |
| | `ph` | aucune | 6.5 à 8.5 |
| | `pression_co2` | pression | 1 à 250 mmHg |
| | `temperature` | `°C` ou `K` | 15 à 45 °C |
| | `dpg` | concentration : `mM`, `µM` | 0 à 15 mM |
| `contenu_oxygene` | hémoglobine | masse par volume : `g/dL`, `g/L` | 0 à 30 g/dL |
| | saturation | aucune, ou `%` | 0 à 1 |
| | pression d'oxygène | pression | 0 à 800 mmHg |
| | `pouvoir` | volume par masse : `mL/g` | 1 à 1.5 mL/g |
| | `solubilite` | `mL/dL/mmHg` | 0.001 à 0.01 mL/dL/mmHg |
| `espace_mort` | volume courant | volume | 1 à 10 000 mL |
| | pression de CO₂ artérielle | pression | 1 à 250 mmHg |
| | pression de CO₂ expirée | pression | 0 à 250 mmHg, pas plus que l'artérielle |
| | `frequence` | par temps : `min⁻¹` | 1 à 300 min⁻¹ |
| `shunt_pulmonaire` | les trois contenus | volume par volume : `mL/dL`, `mL/L` | 0 à 45 mL/dL, dans l'ordre |
| `compliance` | volume | volume | 0 à 10 000 mL |
| | pression | pression : `cmH2O`, `kPa` | 0.01 à 200 cmH2O |
| `ejection_coeur` | volume rempli | volume : `mL`, `L` | 0.1 à 2000 mL |
| | volume restant | volume | 0 à 2000 mL, pas plus que l'autre |
| | `frequence` | par temps : `min⁻¹` | 1 à 600 min⁻¹ |
| `debit_fick` | consommation d'oxygène | volume par temps : `mL/min` | 0.1 à 10 000 mL/min |
| | contenus artériel et veineux | volume par volume : `mL/dL`, `mL/L` | 0 à 45 mL/dL, dans l'ordre |
| `resistance_vasculaire` | pression d'entrée | pression | 0 à 600 mmHg |
| | pression de sortie | pression | −50 à 600 mmHg, pas plus que l'entrée |
| | débit | volume par temps : `L/min` | 10⁻⁶ à 100 L/min |
| `tension_paroi` | pression | pression | 0 à 600 mmHg |
| | rayon | longueur : `mm`, `cm`, `µm` | 0.001 à 200 mm |
| | épaisseur | longueur | 0.0001 à 100 mm |
| `ecoulement_vaisseau` | `rayon` ; `diametre` | longueur : `mm`, `µm` | 0.001 à 200 mm ; 0.002 à 400 mm |
| | `longueur` | longueur : `cm`, `mm` | 0.0001 à 1000 cm |
| | `viscosite` | pression × temps : `mPa·s` | 0.01 à 100 000 mPa·s |
| | `debit` | volume par temps : `mL/min`, `L/min` | 0 à 100 000 mL/min |
| | `difference_pression` | pression | 0 à 600 mmHg |
| | `masse_volumique` | masse par volume : `kg/m³`, `g/cm³` | 100 à 20 000 kg/m³ |
| | `frequence` | par temps : `Hz`, `min⁻¹` | 0.001 à 100 Hz |
| `onde_pouls` | `module` | pression : `MPa`, `kPa` | 0.0001 à 100 000 MPa |
| | `distensibilite` | par pression : `kPa⁻¹`, `mmHg⁻¹` | 10⁻⁷ à 10 kPa⁻¹ |
| | `vitesse` | longueur par temps : `m/s` | 0.01 à 2000 m/s |
| | `epaisseur`, `rayon`, `diametre` | longueur | 0.0001 à 100 mm ; comme ci-dessus |
| | `poisson` | aucune | 0 à 0.5 |
| `clairance` | concentrations (urine, plasma) | quantité ou masse par volume : `mM`, `µM`, `mg/mL`, `mg/dL` | 0 à 5000 mM ou 0 à 1000 mg/mL, de même nature |
| | débit d'urine | volume par temps : `mL/min` | 0 à 500 mL/min |
| `fraction_filtration` | débit de filtration | volume par temps : `mL/min`, `L/j` | 0.001 à 2000 mL/min, pas plus que le plasma |
| | débit de plasma (ou de sang) | volume par temps | 0.001 à 20 000 mL/min |
| | `hematocrite` | aucune ou `%` | 0 à 1, sans 1 |
| `reabsorption_renale` | débit de filtration, débit d'urine | comme ci-dessus | l'urine pas plus que le filtré |
| | concentrations (plasma, urine) | comme `clairance` | comme `clairance` |
| `echange_capillaire` | pression dans le capillaire, pressions oncotiques | pression : `mmHg`, `kPa` | 0 à 200 mmHg |
| | pression dans le tissu | pression | −50 à 200 mmHg |
| | `reflexion` | aucune ou `%` | 0 à 1 |
| | `coefficient` | volume par temps et par pression : `mL/min/mmHg` | 0 à 1000 mL/min/mmHg |
| `pression_osmotique` | concentration | quantité par volume : `mM`, `M` | 0 à 6000 mM |
| | `temperature` | température : `°C`, `K` | 0 à 100 °C |
| | `particules` ; `coefficient` | aucune | 1 à 10 ; 0.1 à 2 |
| | `albumine`, `globulines` | masse par volume : `g/dL`, `g/L` | 0 à 15 g/dL |
| `ph_sang` | bicarbonate | quantité par volume : `mM` | 0.1 à 200 mM |
| | pression de CO₂ | pression | 1 à 250 mmHg |
| | `pk` ; `solubilite` | aucune ; `mM/mmHg` | 5.5 à 6.5 ; 0.01 à 0.1 mM/mmHg |
| `influx_nerveux` | `depolarisation` | potentiel : `mV` | −100 à 100 mV |
| | `courant` | courant par surface : `µA/cm²` | −1000 à 1000 µA/cm² |
| | `duree` ; `duree_courant` ; `debut` | durée : `ms` | 0.1 à 1000 ms ; `debut` dès 0 |
| | `temperature` | température : `°C`, `K` | 0 à 40 °C |
| | `conductance_…` | conductance par surface : `mS/cm²` | 0 à 1000 mS/cm² |
| | `points` | aucune | entier, 10 à 20 000 |
| `constante_espace` | diamètre | longueur : `µm`, `mm` | 0.01 à 5000 µm |
| | résistance de la membrane | résistance × surface : `Ω·cm²`, `kΩ·cm²` | 1 à 10⁷ Ω·cm² |
| | résistivité de l'intérieur | résistance × longueur : `Ω·cm` | 0.1 à 10⁵ Ω·cm |
| `quotient_respiratoire` | oxygène, CO₂ | débit, volume ou quantité : `mL/min`, `L`, `mol` | positifs, de même nature |
| `depense_energie` | oxygène, CO₂ | volume par temps : `mL/min`, `L/j` | 0 à 10 000 mL/min |
| | `azote` | masse par temps : `g/j` | 0 à 100 g/j |
| `force_muscle` | `masse` | masse : `g`, `kg` | 0.001 à 100 000 g |
| | `longueur_fibres` | longueur : `cm`, `mm` | 0.01 à 100 cm |
| | `angle` | angle : `°`, `rad` | 0 à 90°, sans 90° |
| | `masse_volumique` | masse par volume : `g/cm³` | 0.5 à 2 g/cm³ |
| | `section` | surface : `cm²`, `mm²` | 0.0001 à 10 000 cm² |
| | `tension` ; `force` | force par surface : `N/cm²`, `kPa` ; force : `N` | 0.01 à 1000 N/cm² ; 0 à 100 000 N |
| `force_vitesse_muscle` | `force_max`, `a`, force | force : `N`, `mN` | 10⁻⁹ à 100 000 N ; la force dès 0 |
| | `vitesse_max`, `b`, vitesse | longueur par temps : `m/s`, `mm/s` | 10⁻⁹ à 1000 m/s ; la vitesse dès 0 |
| | `courbure` | aucune | 0.01 à 100 |
| `tension_sarcomere` | longueur, filaments, `zone_nue` | longueur : `µm`, `nm` | 0.1 à 20 µm ; `zone_nue` dès 0 |
| `oeil_reduit` | distance | longueur : `cm`, `m`, ou `"infini"` | 1 mm à 10¹² m |
| | `puissance` ; `accommodation` | vergence : `δ` | 1 à 1000 δ ; 0 à 100 δ |
| | `indice` | aucune | 1 à 2 |
| | `longueur` ; `pupille` | longueur : `mm` | 1 à 200 mm ; 0.01 à 50 mm |
| | `taille` ; `angle` | longueur ; angle : `°`, `′` | 10⁻⁶ à 10¹⁰ mm ; 0 à 20° |

Les bornes servent à attraper une erreur d'unité (`175 m`, `70 L`). Elles
sont volontairement larges : une valeur acceptée peut être impossible.

## Sources

Lus pour vérifier les formules : OpenStax, Ermentrout et Terman, OMS, Binks,
Dash et al., Mosing et al., Grinnan et Truwit, Zhang et al., Robson, Hodgkin
et Huxley, Gerstner et al., Mtaweh et al., Mark, Parker, Painter, Seow, Ward
et al. (congrès de 2005), Greivenkamp, Strasburger et al. Quand ils donnent un exemple
chiffré, les tests de Fari le recalculent. Pour les autres articles, seuls
la référence et, quand il existe, le résumé ont été vérifiés (dans PubMed le
plus souvent), pas le texte complet.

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
- A. Binks, *Pulmonary Physiology for Pre-Clinical Students*, Virginia Tech,
  2022, [en accès libre](https://pressbooks.lib.vt.edu/pulmonaryphysiology/),
  chapitres 3, 14, 15 et 16.
- W. O. Fenn, H. Rahn et A. B. Otis, Am J Physiol, 1946, 146:637-653,
  [doi:10.1152/ajplegacy.1946.146.5.637](https://doi.org/10.1152/ajplegacy.1946.146.5.637).
- D. Curran-Everett, Adv Physiol Educ, 2006, 30:58-62,
  [doi:10.1152/advan.00076.2005](https://doi.org/10.1152/advan.00076.2005).
- M. C. Wang et al., Adv Physiol Educ, 2020, 44:145-152,
  [doi:10.1152/advan.00064.2019](https://doi.org/10.1152/advan.00064.2019).
- R. K. Dash, B. Korman et J. B. Bassingthwaighte, Eur J Appl Physiol, 2016,
  116:97-113,
  [doi:10.1007/s00421-015-3228-3](https://doi.org/10.1007/s00421-015-3228-3).
- J. W. Severinghaus, J Appl Physiol, 1979, 46:599-602,
  [doi:10.1152/jappl.1979.46.3.599](https://doi.org/10.1152/jappl.1979.46.3.599).
- J.-A. Collins et al., Breathe, 2015, 11:194-201,
  [doi:10.1183/20734735.001415](https://doi.org/10.1183/20734735.001415).
- M. Mosing et al., Front Vet Sci, 2018, 5:58,
  [doi:10.3389/fvets.2018.00058](https://doi.org/10.3389/fvets.2018.00058).
- H. T. Robertson, Eur Respir J, 2015, 45:1704-1716,
  [doi:10.1183/09031936.00137614](https://doi.org/10.1183/09031936.00137614).
- R. L. Riley et A. Cournand, J Appl Physiol, 1949, 1:825-847,
  [doi:10.1152/jappl.1949.1.12.825](https://doi.org/10.1152/jappl.1949.1.12.825).
- J. Petersson et R. W. Glenny, Eur Respir J, 2014, 44:1023-1041,
  [doi:10.1183/09031936.00037014](https://doi.org/10.1183/09031936.00037014).
- D. C. Grinnan et J. D. Truwit, Crit Care, 2005, 9:472-484,
  [doi:10.1186/cc3516](https://doi.org/10.1186/cc3516).
- T. S. Sigurdsson et L. Lindberg, Pediatr Cardiol, 2020, 41:149-154,
  [doi:10.1007/s00246-019-02238-5](https://doi.org/10.1007/s00246-019-02238-5).
- G. Grafton et al., J Card Fail, 2020, 26:664-672,
  [doi:10.1016/j.cardfail.2019.02.004](https://doi.org/10.1016/j.cardfail.2019.02.004).
- R. Naeije, Intensive Care Med, 2003, 29:526-529,
  [doi:10.1007/s00134-003-1693-3](https://doi.org/10.1007/s00134-003-1693-3).
- Z. Zhang et al., Ann Thorac Surg, 2011, 91:150-156,
  [doi:10.1016/j.athoracsur.2010.06.132](https://doi.org/10.1016/j.athoracsur.2010.06.132).
- L. Robson, *Evaluating Renal Function in Humans*, University of Sheffield,
  [sheffield.pressbooks.pub/renalfunction](https://sheffield.pressbooks.pub/renalfunction/).
- E. H. Starling, J Physiol, 1896, 19:312-326,
  [doi:10.1113/jphysiol.1896.sp000596](https://doi.org/10.1113/jphysiol.1896.sp000596).
- J. R. Levick et C. C. Michel, Cardiovasc Res, 2010, 87:198-210,
  [doi:10.1093/cvr/cvq062](https://doi.org/10.1093/cvr/cvq062).
- OpenStax, *Chemistry 2e*, section 11.4,
  [openstax.org](https://openstax.org/books/chemistry-2e/pages/11-4-colligative-properties).
- S. Nitta et al., Tohoku J Exp Med, 1981, 135:43-49,
  [doi:10.1620/tjem.135.43](https://doi.org/10.1620/tjem.135.43).
- A. L. Hodgkin et A. F. Huxley, J Physiol, 1952, 117:500-544,
  [doi:10.1113/jphysiol.1952.sp004764](https://doi.org/10.1113/jphysiol.1952.sp004764).
- W. Gerstner, W. M. Kistler, R. Naud et L. Paninski, *Neuronal Dynamics*,
  Cambridge University Press, 2014, section 3.2,
  [neuronaldynamics.epfl.ch](https://neuronaldynamics.epfl.ch/online/Ch3.S2.html).
- J. B. de V. Weir, J Physiol, 1949, 109:1-9,
  [doi:10.1113/jphysiol.1949.sp004363](https://doi.org/10.1113/jphysiol.1949.sp004363).
- H. Mtaweh et al., Front Pediatr, 2018, 6:257,
  [doi:10.3389/fped.2018.00257](https://doi.org/10.3389/fped.2018.00257).
- N. M. Mehta et al., Clin Nutr, 2015, 34:151-155,
  [doi:10.1016/j.clnu.2014.02.008](https://doi.org/10.1016/j.clnu.2014.02.008).
- OpenStax, *College Physics*,
  [11.2](https://openstax.org/books/college-physics/pages/11-2-density),
  [12.4](https://openstax.org/books/college-physics/pages/12-4-viscosity-and-laminar-flow-poiseuilles-law),
  [12.5](https://openstax.org/books/college-physics/pages/12-5-the-onset-of-turbulence)
  et [26.1](https://openstax.org/books/college-physics/pages/26-1-physics-of-the-eye).
- R. G. Mark, *Physiological Fluid Mechanics*, cours HST.542J, MIT, 2003,
  d'après des notes de R. Kamm,
  [ocw.mit.edu](https://ocw.mit.edu/courses/hst-542j-quantitative-physiology-organ-transport-systems-spring-2004/5384df8b0795c292af407d5cfb4a3106_fluid_mechanics.pdf).
- K. H. Parker, *Arterial tube laws and wave speeds*, 2021,
  [arXiv:2106.10061](https://arxiv.org/abs/2106.10061).
- P. R. Painter, Theor Biol Med Model, 2008, 5:15,
  [doi:10.1186/1742-4682-5-15](https://doi.org/10.1186/1742-4682-5-15).
- J. J. M. Westenberg et al., J Cardiovasc Magn Reson, 2012, 14:2,
  [doi:10.1186/1532-429X-14-2](https://doi.org/10.1186/1532-429X-14-2).
- P. L. Powell et al., J Appl Physiol, 1984, 57:1715-1721,
  [doi:10.1152/jappl.1984.57.6.1715](https://doi.org/10.1152/jappl.1984.57.6.1715).
- S. R. Ward et R. L. Lieber, J Biomech, 2005, 38:2317-2320,
  [doi:10.1016/j.jbiomech.2004.10.001](https://doi.org/10.1016/j.jbiomech.2004.10.001).
- S. R. Ward et al., congrès de l'International Society of Biomechanics,
  2005, [résumé 502](https://media.isbweb.org/images/conf/2005/abstracts/0502.pdf).
- C. Y. Seow, J Gen Physiol, 2013, 142:561-573,
  [doi:10.1085/jgp.201311107](https://doi.org/10.1085/jgp.201311107).
- A. M. Gordon, A. F. Huxley et F. J. Julian, J Physiol, 1966, 184:170-192,
  [doi:10.1113/jphysiol.1966.sp007909](https://doi.org/10.1113/jphysiol.1966.sp007909).
- D. S. Gokhin et al., Am J Physiol Cell Physiol, 2012, 302:C555-C565,
  [doi:10.1152/ajpcell.00299.2011](https://doi.org/10.1152/ajpcell.00299.2011).
- J. E. Greivenkamp, *Optical Design and Instrumentation I*, cours OPTI-502,
  université d'Arizona, 2019,
  [chapitre 22](https://wp.optics.arizona.edu/jgreivenkamp/wp-content/uploads/sites/11/2019/08/502-22-The-Eye.pdf).
- H. Strasburger, M. Bach et S. P. Heinrich, i-Perception, 2018, 9(2),
  [doi:10.1177/2041669518765850](https://doi.org/10.1177/2041669518765850).
