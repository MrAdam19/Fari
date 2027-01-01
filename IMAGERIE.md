# Médecine en Fari : physique de l'imagerie

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu cette page ni ses fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Sept fonctions pour comprendre comment se forme une image : les rayons X, le
scanner, l'IRM, les ultrasons. **Rien ici ne parle de dose de rayonnement ni
de protection** : ces calculs ne disent pas ce qu'un corps reçoit, et ne
servent pas à régler un appareil. Les règles communes (unités, résultats
indéfinis) et les autres pages sont dans [`MEDECINE.md`](MEDECINE.md).

- [Atténuation des rayons X](#atténuation-des-rayons-x)
- [Unités de Hounsfield](#unités-de-hounsfield)
- [Fréquence de Larmor](#fréquence-de-larmor)
- [Signal d'IRM](#signal-dirm)
- [Écho des ultrasons](#écho-des-ultrasons)
- [Réflexion des ultrasons](#réflexion-des-ultrasons)
- [Doppler du sang](#doppler-du-sang)
- [Unités de chaque argument](#unités-de-chaque-argument)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur. **Toutes les données sont inventées**, sauf celles reprises d'une
publication, qui est alors citée.

## Atténuation des rayons X

`attenuation_rayons_x(energie, couches)` : la part des photons qui traverse
sans être arrêtée ni déviée. Les couches s'écrivent par matière, avec leur
épaisseur ; leur ordre ne change rien.

> Formule (Beer et Lambert) : I / I₀ = e^(−Σ µ·x), avec µ = ρ · (µ/ρ)
>
> Demi-atténuation : ln 2 / µ, l'épaisseur qui arrête la moitié des photons

```
quet r <- attenuation_rayons_x(60 keV, {"muscle": 5 cm, "os": 1 cm})
dist r["transmission"]                           # → 18.64 %
dist r["attenuation"]                            # → 1.67962
quet os <- r["couches"][2]
dist os["coefficient"]                           # → 0.6044 cm⁻¹
dist os["demi_attenuation"]                      # → 1.147 cm
dist os["transmission"]                          # → 54.64 %
```

Pourquoi l'os se voit : à 30 keV, un centimètre d'os arrête bien plus de
photons qu'un centimètre de muscle ; à 100 keV, l'écart est petit.

```
dist attenuation_rayons_x(30 keV, {"os": 1 cm})["transmission"]        # → 7.765 %
dist attenuation_rayons_x(30 keV, {"muscle": 1 cm})["transmission"]    # → 67.22 %
dist attenuation_rayons_x(100 keV, {"os": 1 cm})["transmission"]       # → 70.04 %
dist attenuation_rayons_x(100 keV, {"muscle": 1 cm})["transmission"]   # → 83.71 %
```

Matières connues : `eau`, `air`, `tissu_mou`, `graisse`, `muscle`, `sang`,
`cerveau`, `poumon` (le tissu, sans l'air qu'il contient), `os` (os
compact) et `aluminium`. On peut changer la masse volumique, ou décrire une
autre matière par son coefficient :

```
dist attenuation_rayons_x(70 keV, {"poumon": {"epaisseur": 10 cm, "masse_volumique": 0.26 g/cm³}})["transmission"]   # → 60.71 %
dist attenuation_rayons_x(60 keV, {"résine": {"epaisseur": 3 cm, "coefficient": 0.2 cm⁻¹}})["transmission"]          # → 54.88 %
dist attenuation_rayons_x(60 +/- 2 keV, {"muscle": 5 cm})["transmission"]   # → (34.12 ± 0.58) %
dist attenuation_rayons_x(60 keV, {"bois": 3 cm})    # → ✦ matière inconnue
```

**Limites.** Le calcul vaut pour des photons d'**une seule énergie** et un
faisceau étroit. Un appareil à rayons X émet au contraire des photons de
toutes les énergies : les moins énergiques sont arrêtés d'abord, et le
faisceau change en chemin. Les photons déviés, comptés ici comme perdus,
atteignent en partie le détecteur. De 10 keV à 1 MeV ; entre les énergies
des tableaux du NIST, Fari interpole, avec 0,1 % d'écart au plus avec le
calcul XCOM du NIST pour les énergies essayées.

Sources : Hubbell et Seltzer, NIST, tableaux 1 à 4 ; XCOM.

## Unités de Hounsfield

`unites_hounsfield(energie, matiere)` : le nombre qu'un scanner donne à une
matière. L'eau vaut 0, le vide −1000.

> Formule : HU = 1000 · (µ − µ eau) / µ eau

```
dist unites_hounsfield(60 keV, "graisse")        # → -89.22
dist unites_hounsfield(60 keV, "muscle")         # → 44.39
dist unites_hounsfield(60 keV, "os")             # → 1935
dist unites_hounsfield(100 keV, "os")            # → 1086
dist unites_hounsfield(70 keV, "poumon", {"masse_volumique": 0.26 g/cm³})   # → -741.3
dist unites_hounsfield(70 keV, 0.25 cm⁻¹)        # → 296.1
```

La valeur de l'os change beaucoup avec l'énergie, celle des tissus mous
peu. Le deuxième argument peut aussi être un coefficient d'atténuation.

**Limites.** Une seule énergie, comme plus haut : un vrai scanner donne des
valeurs qui dépendent de sa tension, de ses filtres et de la composition du
tissu. L'AIEA donne comme valeurs typiques −90 pour la graisse, +25 pour le
muscle et +1000 pour l'os compact, avec de larges plages.

Source : AIEA, *Diagnostic Radiology Physics*, équation 11.4 et
tableau 11.1. L'échelle est due à Hounsfield (1973).

## Fréquence de Larmor

`frequence_larmor(champ, {"noyau": "1H"})` : la fréquence à laquelle les
noyaux tournent dans un champ magnétique, celle de l'antenne d'une IRM.

> Formule : f = |γ| · B / 2π

```
dist frequence_larmor(1.5 T)                     # → 63.8662 MHz
dist frequence_larmor(3 T)                       # → 127.732 MHz
dist frequence_larmor(3 T, {"noyau": "13C"})     # → 32.1252 MHz
dist frequence_larmor(1.5)                       # → ✦ le champ s'écrit avec son unité
```

Noyaux : `1H` (sans option), `3He`, `13C`, `19F`, `23Na`, `31P`, `129Xe`.
Pour `3He` et `129Xe`, γ est négatif : le noyau tourne dans l'autre sens, et
Fari donne la fréquence sans son signe.

**Limites.** C'est la fréquence du noyau seul. Dans une molécule, les
électrons la changent très légèrement : c'est ainsi que la graisse et l'eau
se distinguent, à 3,35 millionièmes l'une de l'autre.

Sources : Harris et al. (UICPA, 2001) ; AIEA, tableau 14.1 et chapitre 14.

## Signal d'IRM

`signal_irm(tissu, reglage)` : la force du signal d'un tissu, comparée à
celle de toute son aimantation (1 au plus, pour une densité de 1).

Le tissu : `{"t1": …, "t2": …, "t2_etoile": …, "densite": 1}`. Le réglage :
`sequence`, `tr` (temps de répétition), `te` (temps d'écho), et selon la
séquence `ti` (temps d'inversion) ou `angle`.

> Avec E(t) = e^(−t/T1) :
>
> `"echo_de_spin"` : (1 − 2·E(TR − TE/2) + E(TR)) · e^(−TE/T2)
>
> `"inversion"` : (1 − 2·E(TI) + 2·E(TR − TE/2) − E(TR)) · e^(−TE/T2)
>
> `"echo_de_gradient"` : sin α · (1 − E(TR)) / (1 − cos α · E(TR)) · e^(−TE/T2\*)

T1 et T2 à 1,5 T, d'après l'AIEA (tableau 14.2) :

| Tissu | T1 | T2 |
|-------|----|----|
| substance blanche | 790 ms | 90 ms |
| substance grise | 920 ms | 100 ms |
| liquide céphalorachidien | 4000 ms | 2000 ms |
| muscle | 870 ms | 50 ms |
| graisse | 260 ms | 80 ms |
| foie | 490 ms | 40 ms |

**Écho de spin** (la séquence choisie si rien n'est écrit). Avec un TR et un
TE courts, un T1 court brille ; avec un TR et un TE longs, c'est un T2 long :

```
quet blanche <- {"t1": 790 ms, "t2": 90 ms}
quet liquide <- {"t1": 4000 ms, "t2": 2000 ms}
quet court <- {"tr": 500 ms, "te": 15 ms}
quet long <- {"tr": 4 s, "te": 100 ms}
dist signal_irm(blanche, court)["signal"]        # → 0.388387
dist signal_irm(liquide, court)["signal"]        # → 0.113337
dist signal_irm(blanche, long)["signal"]         # → 0.326839
dist signal_irm(liquide, long)["signal"]         # → 0.592488
dist signal_irm(blanche, court)                  # → {signal: 0.388387, aimantation: 0.458825, decroissance: 0.846482}
```

`aimantation` est ce qui a repoussé avant l'impulsion (entre −1 et 1), et
`decroissance` ce qui reste au moment de l'écho.

**Inversion**, pour éteindre un tissu : `ti_annulation` est le TI qui rend
son signal nul. Avant lui, le signal est négatif (une image n'en montre
souvent que la taille).

```
quet graisse <- {"t1": 260 ms, "t2": 80 ms}
quet r <- signal_irm(graisse, {"sequence": "inversion", "tr": 4 s, "te": 15 ms, "ti": 100 ms})
dist r["signal"]                                 # → -0.299631
dist r["ti_annulation"]                          # → 180.2 ms
dist signal_irm(graisse, {"tr": 4 s, "te": 15 ms, "ti": 100 ms})   # → ✦ « ti » ne sert qu'à l'inversion
```

**Écho de gradient**, avec une impulsion plus petite que 90° et le T2\* du
tissu. `angle_ernst` est l'angle qui donne le signal le plus fort :
cos θ = E(TR).

```
quet r <- signal_irm({"t1": 790 ms, "t2_etoile": 45 ms}, {"sequence": "echo_de_gradient", "tr": 20 ms, "te": 5 ms, "angle": 15°})
dist r["signal"]                                 # → 0.099444
dist r["angle_ernst"]                            # → 12.84°
```

`{"formule": "simple"}` donne les formules des manuels, qui négligent TE
devant TR : 1 − E(TR), ou 1 − 2·E(TI) + E(TR).

```
dist signal_irm({"t1": 790 ms, "t2": 90 ms}, {"tr": 500 ms, "te": 15 ms, "formule": "simple"})["signal"]   # → 0.396963
```

**Limites.** Ces formules supposent des impulsions parfaites, un tissu
homogène, de nombreuses répétitions, et qu'il ne reste rien de l'aimantation
transversale avant chaque impulsion. Elles ne valent pas pour les séquences
rapides qui la réutilisent. T1 dépend du champ de l'aimant ; les valeurs
publiées varient d'une étude à l'autre.

Sources : Barral et al. (2010), équations 1 et 2, dont l'écho de spin est le
cas sans inversion ; AIEA, chapitre 14 (écho de gradient, angle d'Ernst).
Les trois formules ont été comparées à une simulation des équations de Bloch,
impulsion par impulsion : mêmes nombres sur 300 cas tirés au hasard.

## Écho des ultrasons

`echo_ultrasons(frequence, profondeur)`, ou `echo_ultrasons(frequence,
duree)` : longueur d'onde, durée de l'aller-retour, et la cadence la plus
rapide qui laisse à l'écho le temps de revenir.

> Formules : λ = c / f ; z = c·t / 2 ; cadence maximale = c / (2·z)
>
> Atténuation de l'aller-retour, en dB : 2 · α · f · z

```
quet e <- echo_ultrasons(5 MHz, 4 cm, {"attenuation": 0.7 dB/cm/MHz})
dist e["longueur_onde"]                          # → 0.3080 mm
dist e["duree"]                                  # → 51.95 µs
dist e["cadence_max"]                            # → 19.25 kHz
dist e["attenuation"]                            # → 28.00 dB
dist e["reste"]                                  # → 0.1585 %
dist echo_ultrasons(5 MHz, 100 µs)["profondeur"]      # → 7.700 cm
```

Une fréquence haute montre des détails plus fins, mais s'affaiblit plus vite.
C'est le choix à faire dans toute échographie :

```
dist echo_ultrasons(3 MHz, 10 cm, {"attenuation": "foie"})["attenuation"]    # → 57.60 dB
dist echo_ultrasons(10 MHz, 10 cm, {"attenuation": "foie"})["attenuation"]   # → 192.0 dB
```

La célérité vaut 1540 m/s, celle que supposent les appareils ;
`{"celerite": 1450 m/s}` la change. L'atténuation s'écrit en dB/cm/MHz, en
dB/cm (à cette fréquence même), ou par un nom : `graisse` (0.52), `foie`
(0.96), `sang` (0.17), `muscle` (1.2).

**Limites.** `reste` ne compte que l'atténuation ; l'écho est encore plus
faible, car le tissu ne renvoie qu'une petite part de l'onde. L'atténuation proportionnelle à la
fréquence est une approximation, bonne pour les tissus mous ; elle est fausse
pour l'eau (elle y suit le carré de la fréquence) et Fari n'a donc pas de nom
pour elle, ni pour l'os et l'air.

Source : AIEA, chapitre 12 et tableau 12.1. L'exemple d'OpenStax (0,22 mm à
7 MHz) donne le même nombre.

## Réflexion des ultrasons

`reflexion_ultrasons(premier, second)` : la part de l'intensité qui rebondit
à la frontière de deux milieux, donnés par leur nom ou par leur impédance.

> Formules : amplitude = (Z₂ − Z₁) / (Z₂ + Z₁) ; part réfléchie = amplitude² ;
> Z = masse volumique × célérité

```
quet r <- reflexion_ultrasons("graisse", "muscle")
dist r["reflechi"]                               # → 1.402 %
dist r["amplitude"]                              # → 0.118421
dist reflexion_ultrasons("muscle", "air")["reflechi"]    # → 99.90 %
dist reflexion_ultrasons(1.7e6 kg/m²/s, 7.8e6 kg/m²/s)["reflechi"]        # → 41.23 %
dist reflexion_ultrasons("eau", 1060 kg/m³ * 1570 m/s)["reflechi"]        # → 0.2693 %
dist reflexion_ultrasons("muscle", "os")         # → ✦ l'impédance de l'os varie : l'écrire
```

De l'air arrête presque tout : derrière lui, on ne voit plus rien. Une
amplitude négative veut dire que l'onde revient inversée.

Milieux connus, en 10⁶ kg/(m²·s) : `air` (0.000429), `eau` (1.50), `graisse`
(1.34), `foie` (1.65), `sang` (1.66), `muscle` (1.70).

**Limites.** L'onde arrive droit sur une frontière plane, plus large que sa
longueur d'onde. Dans un organe, la plupart des échos viennent de petits
obstacles qui dispersent l'onde, ce que cette formule ne décrit pas.

Sources : OpenStax, *College Physics*, section 17.7 (1,4 % entre la graisse
et le muscle) ; AIEA, équation 12.9, et tableau 12.1 pour le foie.

## Doppler du sang

`doppler_sang(frequence, vitesse)`, ou `doppler_sang(frequence, decalage)` :
le changement de fréquence de l'écho du sang qui bouge. Une vitesse positive
va vers la sonde.

> Formules : Δf = 2 · f₀ · v · cos θ / c ; vitesse limite = cadence · c / (4 · f₀ · cos θ)

```
dist doppler_sang(2.5 MHz, 20 cm/s)["decalage"]                      # → 649.4 Hz
dist doppler_sang(5 MHz, 60 cm/s, {"angle": 60°})["decalage"]        # → 1948 Hz
dist doppler_sang(5 MHz, 1.948 kHz, {"angle": 60°})["vitesse"]       # → 60.00 cm/s
dist doppler_sang(5 MHz, 1 kHz, {"angle": 90°})  # → ✦ à 90°, aucun décalage
```

`angle` est l'angle entre le faisceau et le vaisseau (0° sinon). Plus il est
grand, plus une petite erreur sur lui compte : à 60°, deux degrés changent la
vitesse de 6 %.

```
dist doppler_sang(5 MHz, 1.948 kHz, {"angle": (60 +/- 2) * 1°})["vitesse"]   # → (60.0 ± 3.6) cm/s
```

**Repliement.** Un appareil qui émet par impulsions ne voit le sang qu'une
fois par impulsion. Au-delà de la moitié de la `cadence`, le décalage est mal
lu, comme la roue d'une voiture qui semble tourner à l'envers dans un film :

```
quet d <- doppler_sang(5 MHz, 60 cm/s, {"angle": 60°, "cadence": 3 kHz})
dist d["repliement"]                             # → vrai
dist d["vitesse_limite"]                         # → 46.20 cm/s
dist d["vitesse_affichee"]                       # → -32.40 cm/s
```

Avec `profondeur`, Fari donne aussi `cadence_max` (l'écho doit revenir avant
l'impulsion suivante), et s'en sert si aucune cadence n'est écrite :

```
quet d <- doppler_sang(5 MHz, 60 cm/s, {"angle": 60°, "profondeur": 5 cm})
dist d["cadence_max"]                            # → 15.40 kHz
dist d["vitesse_limite"]                         # → 237.2 cm/s
```

**Limites.** Une seule vitesse, un seul angle : dans un vaisseau, le sang va
plus vite au centre qu'au bord, et l'appareil reçoit tout un mélange. La
fonction calcule une vitesse et ne dit rien de l'état d'un vaisseau. Pour le
son d'une source qui bouge, voir `doppler` dans [`PHYSIQUE.md`](PHYSIQUE.md).

Sources : AIEA, équations 12.18 à 12.20 ; OpenStax, *College Physics*,
section 17.7 (649 Hz).

## Unités de chaque argument

| Fonction | Argument | Unité à écrire | Bornes acceptées |
|----------|----------|----------------|------------------|
| `attenuation_rayons_x`, `unites_hounsfield` | énergie | énergie : `keV`, `MeV` | 10 keV à 1 MeV |
| | épaisseur | longueur : `cm`, `mm` | 0 à 1 km |
| | `masse_volumique` | `g/cm³`, `kg/m³` | 0.00001 à 25 g/cm³ |
| | `coefficient` | `cm⁻¹`, `mm⁻¹`, ou `cm²/g` avec `masse_volumique` | 0 à 10 000 cm⁻¹, 0 à 1000 cm²/g |
| `frequence_larmor` | champ | `T`, `mT` | 1 µT à 100 T |
| `signal_irm` | `t1`, `t2`, `t2_etoile` | durée : `ms`, `s` | 0.01 ms à 100 s ; T2 ≤ 2 × T1, T2\* ≤ T2 |
| | `tr`, `te`, `ti` | durée | TE < TR ; TI + TE ≤ TR |
| | `angle` | `°`, `deg`, `rad` | 0 à 180° |
| | `densite` | aucune (relative) ; 1 sinon | 0 à 1000 |
| `echo_ultrasons`, `doppler_sang` | fréquence | `MHz`, `kHz` | 20 kHz à 1 GHz |
| | profondeur | longueur | 1 µm à 10 m |
| | durée | `µs`, `ms` | 0.001 µs à 100 ms |
| | `celerite` | vitesse ; 1540 m/s sinon | 100 à 10 000 m/s |
| | `attenuation` | `dB/cm/MHz` ou `dB/cm` | 0 à 1000 dB/cm/MHz |
| `reflexion_ultrasons` | milieu | un nom, ou `kg/m²/s`, `Pa·s/m` | 1 à 10⁹ kg/(m²·s) |
| `doppler_sang` | vitesse | `cm/s`, `m/s` | −50 à 50 m/s |
| | décalage | `Hz`, `kHz` | −10 à 10 MHz |
| | `angle` | `°`, `deg`, `rad` ; 0° sinon | 0 à 180° |
| | `cadence` | `kHz`, `Hz` | 1 Hz à 10 MHz |

`60°` est pour Fari un nombre de radians : un angle calculé en radians
convient donc aussi. `60` sans rien est refusé.

## Sources

Lus pour vérifier les formules et les valeurs : les tableaux du NIST, les
chapitres de l'AIEA, Harris et al., Barral et al. et OpenStax. Pour Hounsfield,
seuls la référence et le résumé ont été vérifiés, pas le texte complet.

- J. H. Hubbell et S. M. Seltzer, *Tables of X-Ray Mass Attenuation
  Coefficients and Mass Energy-Absorption Coefficients*, NISTIR 5632, NIST,
  [physics.nist.gov/xaamdi](https://physics.nist.gov/PhysRefData/XrayMassCoef/cover.html)
  (tableaux 1 à 4 ; compositions de l'ICRU, rapport 44).
- NIST, XCOM: *Photon Cross Sections Database*,
  [physics.nist.gov/xcom](https://physics.nist.gov/PhysRefData/Xcom/html/xcom1.html).
- D. R. Dance et al. (dir.), *Diagnostic Radiology Physics: A Handbook for
  Teachers and Students*, AIEA, Vienne, 2014, chapitres 11, 12 et 14,
  [iaea.org](https://www-pub.iaea.org/MTCD/Publications/PDF/Pub1564webNew-74666420.pdf).
- G. N. Hounsfield, Br J Radiol, 1973, 46:1016-1022,
  [doi:10.1259/0007-1285-46-552-1016](https://doi.org/10.1259/0007-1285-46-552-1016).
- R. K. Harris et al., Pure Appl Chem, 2001, 73:1795-1818,
  [doi:10.1351/pac200173111795](https://doi.org/10.1351/pac200173111795).
- J. K. Barral et al., Magn Reson Med, 2010, 64:1057-1067,
  [doi:10.1002/mrm.22497](https://doi.org/10.1002/mrm.22497).
- OpenStax, *College Physics*, section 17.7,
  [openstax.org](https://openstax.org/books/college-physics/pages/17-7-ultrasound).
