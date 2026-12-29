# Médecine en Fari : physiologie

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.

Quatre fonctions : pression moyenne, débit cardiaque, potentiel de
membrane, indice de masse corporelle. Les règles communes (unités, cases à
zéro, intervalles) et les autres pages sont dans
[`MEDECINE.md`](MEDECINE.md).

- [Pression artérielle moyenne](#pression-artérielle-moyenne)
- [Débit cardiaque](#débit-cardiaque)
- [Potentiel de membrane](#potentiel-de-membrane)
- [Indice de masse corporelle](#indice-de-masse-corporelle)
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

Les bornes servent à attraper une erreur d'unité (`175 m`, `70 L`). Elles
sont volontairement larges : une valeur acceptée peut être impossible.

## Sources

Lus pour vérifier les formules : OpenStax, Ermentrout et Terman, OMS. Quand
ils donnent un exemple chiffré, les tests de Fari le recalculent. Pour les
autres articles, seuls la référence et, quand il existe, le résumé ont été
vérifiés (dans PubMed le plus souvent), pas le texte complet.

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
