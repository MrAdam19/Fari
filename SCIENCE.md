# Science en Fari

Fari calcule avec des **grandeurs physiques** : un nombre et son unité
(`30 km/h`, `9.81 m/s²`, `20 °C`), et, pour une mesure, son incertitude
(`9.81 ± 0.02 m/s²`). Les unités se convertissent, se simplifient et se
vérifient : additionner des mètres et des secondes est une erreur, pas un
résultat faux. Les incertitudes se propagent d'elles-mêmes dans les
calculs, selon les règles du GUM (le guide international de l'expression
des incertitudes), et les constantes de la physique sont celles du
CODATA 2022.

Les programmes de [`exemples/science/`](exemples/science/) montrent tout
cela en action. La chimie (éléments, réactions, pH, oxydoréduction,
radioactivité…) a sa propre page : [CHIMIE.md](CHIMIE.md), de même que la
physique (mécanique, circuits, optique, simulations…) :
[PHYSIQUE.md](PHYSIQUE.md), la biologie (séquences, génétique,
populations…) : [BIOLOGIE.md](BIOLOGIE.md), la médecine (biostatistique,
épidémiologie, physiologie, physique de l'imagerie, génétique des
familles ; calcul et apprentissage, pas de soin ; relu par aucun
spécialiste) : [MEDECINE.md](MEDECINE.md), l'astronomie (positions,
levers et couchers, éclipses, astrophysique…) :
[ASTRONOMIE.md](ASTRONOMIE.md),
les données d'expériences (tableaux de mesures, ajustements, barres
d'erreur, signaux…) : [DONNEES.md](DONNEES.md), et les capteurs (cartes
Arduino, ports série, acquisition…) : [CAPTEURS.md](CAPTEURS.md).

- [Premier aperçu](#premier-aperçu)
- [Écrire une grandeur](#écrire-une-grandeur)
- [Convertir](#convertir)
- [Calculer avec des unités](#calculer-avec-des-unités)
- [Températures](#températures)
- [Angles et fréquences](#angles-et-fréquences)
- [Mesures et incertitudes](#mesures-et-incertitudes)
- [Évaluer une incertitude](#évaluer-une-incertitude)
- [Comparer une mesure à une référence](#comparer-une-mesure-à-une-référence)
- [Chiffres significatifs](#chiffres-significatifs)
- [Constantes](#constantes)
- [Fonctions mathématiques](#fonctions-mathématiques)
- [Lire une grandeur dans un texte](#lire-une-grandeur-dans-un-texte)
- [Unités connues](#unités-connues)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
quet v <- 30 km/h
dist v en m/s                         # → 8.33333333333 m/s
dist 100 km / 2 h                     # → 50 km/h
dist 2 kg * 9.81 m/s²                 # → 19.62 kg·m/s²
dist (2 kg * 9.81 m/s²) en N          # → 19.62 N
dist 20 °C en K                       # → 293.15 K

quet L <- 1.20 ± 0.01 m
quet T <- 2.20 ± 0.02 s
dist 4 * π² * L / T²                  # → (9.8 ± 0.2) m/s²
dist constante("G")                   # → (6.67430 ± 0.00015)×10⁻¹¹ m³/(kg·s²)
```

## Écrire une grandeur

Une unité s'écrit **après un nombre, séparée par une espace**, ses
symboles collés entre eux :

```
dist 5 m                              # → 5 m
dist 9.81 m/s²                        # → 9.81 m/s²
dist 3.5 kΩ                           # → 3.5 kΩ
dist 4186 J/(kg·K)                    # → 4186 J/(kg·K)
dist 6 kg·m²·s⁻²                      # → 6 kg·m²/s²
dist -40 °C                           # → -40 °C
dist 5 minutes                        # → 5 min
dist 50 kg * 15 %                     # → 7.5 kg
dist 3 ‰ en %                         # → 0.3 %
```

- **Produit** : `·` ou `*` (`N·m`, `N*m`). **Quotient** : `/`. Ce qui suit
  un `/` reste au dénominateur jusqu'au `/` suivant : `W/m·K` se lit
  W/(m·K), comme dans les tables.
- **Puissances** : `m²`, `s⁻¹`, ou `m^2`, `s^-1`.
- **Préfixes** : de `q` (10⁻³⁰) à `Q` (10³⁰) : `km`, `mL`, `µF` (ou
  `uF`), `MHz`, `kWh`, `mmol`, `GPa`, `Mpc`…
- Une unité peut aussi s'écrire en toutes lettres : `5 minutes`,
  `3 kilomètres`.
- Comme la puissance, l'unité colle à son nombre : `1/2 m` vaut 1/(2 m).
  Pour un demi-mètre, écrivez `0.5 m`.
- `15 %` est un pourcentage quand rien ne le suit (`reel(15 %)`,
  `[5 %, 20 %]`, `50 kg * 15 %`) ; suivi d'un nombre, `%` reste le reste
  de la division (`10 % 3` vaut 1). Un pourcentage disparaît dans un
  produit avec une autre unité (15 % de 50 kg font 7.5 kg).

Une **expression** se met dans une unité en la multipliant par une
grandeur (`x * 1 m`), ou avec `grandeur` :

```
quet x <- 3
dist x * 1 m                          # → 3 m
dist grandeur(x + 1, "km/h")          # → 4 km/h
dist unite("km") * 7                  # → 7 km
```

`unite(g)` donne le texte de l'unité d'une grandeur ; `g.valeur` sa
valeur (un nombre ordinaire) :

```
quet v <- 30 km/h
dist v.valeur                         # → 30.0
dist v.unite                          # → km/h
dist v.nature                         # → vitesse
dist v.dimension                      # → L·T⁻¹
dist type(v)                          # → grandeur
```

## Convertir

`en` convertit dans une autre unité de même dimension ; `.en("…")` et
`convertir(g, "…")` font de même avec une unité écrite dans un texte (ou
l'unité d'une autre grandeur) :

```
dist 72 km/h en m/s                   # → 20 m/s
dist 1 kWh en J                       # → 3600000 J
dist 1 ua en km                       # → 149597870.7 km
dist 1 atm en Torr                    # → 760 Torr
dist (5 m).en("ft")                   # → 16.4041994751 ft
dist convertir(3 h, "min")            # → 180 min
dist 5 m en s                         # → ✦ …
```

La dernière ligne s'arrête sur une erreur : « conversion impossible : 5 m
(longueur) en s (durée) ».

`en` s'applique à tout ce qui le précède, jusqu'à une comparaison :
`a + b en km` convertit `a + b`.

- `g.si` (ou `en_si(g)`) : dans les unités de base du SI.
- `simplifier(g)` : une unité composée devient l'unité SI qui porte un
  nom (kg·m/s² → N, J/N → m) ; une unité sans nom ne change pas.
- `prefixe(g)` : le préfixe qui met la valeur entre 1 et 1000.

```
dist (3 km/h).si                      # → 0.833333333333 m/s
dist simplifier(2 kg * 3 m/s²)        # → 6 N
dist simplifier(1 J / 1 N)            # → 1 m
dist prefixe(0.0047 F)                # → 4.7 mF
dist prefixe(2500000 Hz)              # → 2.5 MHz
```

## Calculer avec des unités

Les opérations vérifient les dimensions et combinent les unités :

```
dist 3 m + 50 cm                      # → 3.5 m
dist 50 cm + 3 m                      # → 350 cm
dist 100 km / 2 h                     # → 50 km/h
dist (3 m)²                           # → 9 m²
dist racine(16 m²)                    # → 4 m
dist 5 m > 3 cm                       # → vrai
dist 1 km == 1000 m                   # → vrai
dist 5 m + 3 s                        # → ✦ …
```

- `+` et `-` gardent l'unité du premier terme.
- Une grandeur sans dimension redevient un **nombre** : `1 km / 1 m`
  vaut `1000.0`, `50 Hz * 2 s` vaut `100.0`.
- Des unités de même dimension se fondent dans un produit :
  `2 km * 300 m` donne `0.6 km²`.
- Les fonctions qui attendent un nombre (`sin`, `exp`, `ln`…) refusent
  une grandeur qui a une dimension : `exp(5 m)` est une erreur.
- `attendre(0.5 s)` attend une demi-seconde.

```
dist 1 km / 1 m                       # → 1000.0
dist 2 km * 300 m                     # → 0.6 km²
dist moyenne([1 m, 2 m, 60 cm])       # → 1.2 m
dist max(3 m, 2 km)                   # → 2 km
dist somme([1 h, 30 min])             # → 1.5 h
```

## Températures

`°C` et `°F` seuls sont des **températures repérées** : le zéro de
l'échelle n'est pas le zéro absolu. Fari applique les règles de la
physique :

- convertir passe d'une échelle à l'autre (`20 °C en K` vaut 293.15 K) ;
- un repère plus ou moins un écart reste un repère (`20 °C + 5 K`) ;
- la différence de deux repères est un **écart**, en kelvins ;
- additionner deux repères, ou multiplier un repère, est une erreur qui
  explique quoi faire.

```
dist 20 °C en K                       # → 293.15 K
dist 100 °C en °F                     # → 212 °F
dist 20 °C + 5 K                      # → 25 °C
dist 80 °C - 20 °C                    # → 60 K
dist 1 kg * 4186 J/(kg·K) * (80 °C - 20 °C)  # → 251160 J
dist 2 * 20 °C                        # → ✦ …
```

Dans une unité composée (`J/(kg·°C)`), `°C` est une échelle d'écart, la
même que le kelvin. Pour `PV = nRT`, convertissez la température en
kelvins.

## Angles et fréquences

Les angles (`rad`, `deg` ou `°`, `tr`, `′`, `″`) sont sans dimension. Fari
les garde quand ils ont un sens (`rad/s`, `rad`) et les retire quand ils
disparaissent en physique : ω × r donne des m/s.

```
dist sin(30 deg)                      # → 0.5
dist 2 rad/s * 3 s                    # → 6 rad
dist 2 rad/s * 0.5 m                  # → 1 m/s
dist 50 Hz en rad/s                   # → 314.159265359 rad/s
dist 3000 tr/min en Hz                # → 50 Hz
```

Un hertz est un tour par seconde : `50 Hz en rad/s` donne ω = 2πf.

Écrit collé au nombre, `30°` reste l'angle exact des mathématiques
(`sin(30°)` vaut `1/2`) ; `30 deg` est une grandeur.

## Mesures et incertitudes

`±` (ou `+/-`) écrit une mesure et son **incertitude-type** :

```
quet g <- 9.81 ± 0.02 m/s²
dist g                                # → (9.81 ± 0.02) m/s²
dist g.incertitude                    # → 0.02 m/s²
dist g.incertitude_relative           # → 0.002038736
dist type(g)                          # → mesure
dist mesure(5, 0.1, "cm")             # → (5.0 ± 0.1) cm
```

Les incertitudes se **propagent** dans tous les calculs, au premier ordre
(u² = Σ (∂f/∂xᵢ · uᵢ)²). Chaque mesure est indépendante des autres ; une
même mesure utilisée deux fois l'est en connaissance de cause : `x - x`
vaut exactement 0 ± 0.

```
quet m <- 2.00 ± 0.01 kg
quet a <- 9.81 ± 0.02 m/s²
dist m * a en N                       # → (19.62 ± 0.11) N
quet x <- 10.0 ± 0.5 m
dist x - x                            # → 0 m
dist racine(x * x)                    # → (10.0 ± 0.5) m
```

L'affichage arrondit l'incertitude à deux chiffres significatifs (un seul
quand le second est un zéro) et la valeur à la même décimale. Les nombres
très grands ou très petits passent en notation scientifique.

`bilan_incertitudes(g)` dit d'où vient l'incertitude : la part de chaque
mesure d'origine, en pourcentage.

```
quet L <- 1.20 ± 0.01 m
quet T <- 2.20 ± 0.02 s
quet g <- 4 * π² * L / T²
dist g                                # → (9.8 ± 0.2) m/s²
dist bilan_incertitudes(g)[1]["part"]  # → 82.6
```

Ici, 82,6 % de l'incertitude vient de la période T.

## Évaluer une incertitude

- **Type A**, à partir de mesures répétées : `incertitude_type_a(liste)`
  (ou `mesure(liste)`) donne la moyenne ± s/√n.
- **Type B**, à partir d'une demi-étendue a : `incertitude_type_b(a)`
  donne a/√3 (loi uniforme) ; `"triangulaire"` donne a/√6,
  `"normale"` a/2.
- **Lecture sur une graduation** : `mesure_graduee(valeur, graduation)`
  donne la valeur ± graduation/√12.
- **Incertitude élargie** : `incertitude_elargie(g)` vaut 2·u (environ
  95 % de confiance) ; `incertitude_elargie(g, 3)`, 3·u.

```
dist incertitude_type_a([9.79 m/s², 9.82 m/s², 9.80 m/s², 9.83 m/s²])  # → (9.8100 ± 0.0091) m/s²
dist incertitude_type_b(0.05 V)       # → 0.0288675134595 V
dist mesure_graduee(12.3 cm, 1 mm)    # → (12.300 ± 0.029) cm
dist incertitude_elargie(9.81 ± 0.02 m/s²)  # → 0.04 m/s²
```

## Comparer une mesure à une référence

L'**écart normalisé** (ou z-score) mesure la distance entre deux valeurs
en nombre d'incertitudes : |a − b| / √(u(a)² + u(b)²). Deux valeurs sont
dites compatibles quand il vaut au plus 2.

```
quet g <- 9.79 ± 0.03 m/s²
dist ecart_normalise(g, 9.81 m/s²)    # → 0.6666666667
dist compatibles(g, constante("g"))   # → vrai
```

## Chiffres significatifs

`chiffres_significatifs(g, n)` (ou `g.chiffres(n)`) arrondit à n chiffres
significatifs et les affiche, zéros compris :

```
dist chiffres_significatifs(9.80665 m/s², 3)  # → 9.81 m/s²
dist (9.8 m/s²).chiffres(3)           # → 9.80 m/s²
dist (1234.5 J).chiffres(2)           # → 1.2×10³ J
```

## Constantes

`constante(nom)` donne une constante par son symbole ou son nom en
toutes lettres ; `constantes()` les donne toutes, avec leur description.
Les valeurs sont celles du **CODATA 2022** (NIST) ; les sept constantes
qui définissent le SI depuis 2019 sont exactes, les autres portent leur
incertitude.

```
dist constante("c")                   # → 299792458 m/s
dist constante("vitesse de la lumière")  # → 299792458 m/s
dist constante("NA")                  # → 6.02214076×10²³ mol⁻¹
dist constante("me")                  # → (9.1093837139 ± 0.0000000028)×10⁻³¹ kg
dist constante("R")                   # → 8.31446261815 J/(mol·K)
dist constantes()["G"]["description"] # → constante gravitationnelle
```

| Symbole | Constante |
|---|---|
| `c` | vitesse de la lumière dans le vide |
| `h`, `ħ` (`hbar`) | constante de Planck, constante réduite |
| `e` | charge élémentaire |
| `k` (`kB`) | constante de Boltzmann |
| `NA` | constante d'Avogadro |
| `R` | constante des gaz parfaits |
| `F` | constante de Faraday |
| `σ` (`sigma`) | constante de Stefan-Boltzmann |
| `b` | constante de Wien |
| `Vm` | volume molaire d'un gaz parfait (0 °C, 1 atm) |
| `g` | pesanteur normale, 9,806 65 m/s² |
| `atm` | atmosphère normale |
| `G` | constante gravitationnelle |
| `ε0`, `µ0`, `Z0` | permittivité, perméabilité et impédance du vide |
| `me`, `mp`, `mn`, `mµ`, `mα`, `md` | masses de l'électron, du proton, du neutron, du muon, de la particule α, du deuton |
| `mu` | constante de masse atomique (1 Da) |
| `α` (`alpha`) | constante de structure fine |
| `a0`, `R∞` (`Rinf`), `re`, `λC` | rayon de Bohr, constante de Rydberg, rayon classique de l'électron, longueur d'onde de Compton |
| `µB`, `µN` | magnétons de Bohr et nucléaire |
| `Eh` | énergie de Hartree |
| `Φ0`, `KJ`, `RK` | quantum de flux, constantes de Josephson et de von Klitzing |
| `ua`, `al`, `pc` | unité astronomique, année-lumière, parsec |
| `M☉` (`Msoleil`), `R☉`, `L☉` | masse, rayon et luminosité du Soleil |
| `M⊕` (`Mterre`), `R⊕` (`Rterre`), `Réq` | masse, rayon moyen et rayon équatorial de la Terre |
| `Mlune`, `Rlune`, `dlune` | masse, rayon de la Lune, distance Terre-Lune |

Les masses du Soleil, de la Terre et de la Lune viennent de leur
paramètre gravitationnel GM (connu très précisément) divisé par G : leur
incertitude est celle de G.

## Fonctions mathématiques

Avec une grandeur ou une mesure, les fonctions mathématiques tiennent
compte de l'unité et propagent l'incertitude :

| Fonction | Avec une grandeur |
|---|---|
| `racine`, `√`, `racine_cubique`, `racine_n` | racine de l'unité (`racine(16 m²)` vaut 4 m) |
| `puissance(g, n)`, `g ** n`, `g²` | puissance de l'unité |
| `abs`, `signe` | |
| `sin`, `cos`, `tan` | un angle (`rad`, `deg`, `tr`) ou un nombre |
| `asin`, `acos`, `atan`, `atan2` | un angle en radians |
| `exp`, `ln`, `log`, `log2`, `sinh`… | un nombre sans dimension |
| `hypot(a, b)` | deux grandeurs de même dimension |
| `arrondir(g, n)`, `plancher`, `plafond`, `troncature` | dans l'unité de la grandeur |
| `min`, `max`, `somme`, `moyenne`, `mediane`, `ecart_type`, `variance` | grandeurs de même dimension |
| `entier`, `reel` | seulement sans dimension |

```
dist hypot(3 m, 4 m)                  # → 5 m
dist arrondir(2.567 m, 1)             # → 2.6 m
dist exp(0 ± 0.1)                     # → 1.0 ± 0.1
dist acos(0.5) en deg                 # → 60°
```

La dernière ligne : `acos` d'un nombre seul est un calcul des
mathématiques (en radians), que `en deg` convertit.

## Lire une grandeur dans un texte

`grandeur("…")` et `mesure("…")` lisent une grandeur écrite dans un texte
(un fichier de mesures, une saisie) : virgule ou point décimal,
`×10²³` ou `e23`, unités en symboles ou en toutes lettres.

```
dist grandeur("9,81 ± 0,02 m/s²")     # → (9.81 ± 0.02) m/s²
dist grandeur("6.02214076×10²³ mol⁻¹")  # → 6.02214076×10²³ mol⁻¹
dist grandeur("30 kilomètres par heure") en m/s  # → 8.33333333333 m/s
dist grandeur(5, "joule par kilogramme et par kelvin")  # → 5 J/(kg·K)
```

## Unités connues

`unites()` donne toutes les unités ; `unites("vitesse")` ou `unites(5 m)`
celles d'une grandeur ; `nature(…)` et `dimension(…)` disent ce que mesure
une unité.

```
dist unites("vitesse")                # → ["m/s", "km/h", "kn", "mph"]
dist nature("J/(kg·K)")               # → capacité thermique massique
dist dimension("N")                   # → L·M·T⁻²
dist meme_dimension("J", "N·m")       # → vrai
```

| Domaine | Unités (et leur symbole) |
|---|---|
| Base du SI | mètre `m`, kilogramme `kg` (gramme `g`), seconde `s`, ampère `A`, kelvin `K`, mole `mol`, candela `cd` |
| Dérivées du SI | `Hz` `N` `Pa` `J` `W` `C` `V` `F` `Ω` (`ohm`) `S` `Wb` `T` `H` `lm` `lx` `Bq` `Gy` `Sv` `kat` `rad` `sr` |
| Températures | `°C`, `°F` (repérées), `K` |
| Durées | `min`, `h`, `j` (jour), `sem`, `a` (année julienne : `ka`, `Ma`, `Ga`) |
| Volumes, surfaces, masses | `L` (ou `l`), `ha`, `are`, `t` (tonne), `Da` (ou `u`) |
| Énergie, puissance, pression | `eV`, `cal`, `Cal`, `Wh`, `erg`, `dyn`, `kgf`, `bar`, `atm`, `mmHg`, `cmH2O`, `Torr`, `psi`, `cv`, `hp` |
| Électricité, chimie, radioactivité | `Ah`, `M` (mol/L), `Ci` |
| Astronomie, atomes | `ua`, `al`, `pc`, `Å` |
| Angles | `deg` (ou `°`), `′`, `″`, `mas`, `tr`, `rpm` |
| Rapports | `%`, `‰`, `‱`, `ppm`, `ppb` |
| Anglo-saxonnes, marine | `po` (pouce), `ft`, `yd`, `mi`, `nmi`, `kn` (nœud), `mph`, `lb`, `oz`, `gal` |

## Bon à savoir

- Une unité suit un nombre écrit dans le code, séparée par une espace :
  `x m` n'est pas une grandeur, `x * 1 m` en est une.
- `5 m/s/s` vaut 5 m/s² ; `10 m/s*2` vaut (10 m/s)·2 : la plus longue
  suite qui forme une unité est prise.
- Les valeurs sont des réels (64 bits) : 12 chiffres significatifs à
  l'affichage. `g.valeur` donne la valeur exacte du calcul.
- `type(g)` vaut `"grandeur"`, ou `"mesure"` quand il y a une
  incertitude ; `est_grandeur(x)`, `est_mesure(x)` le testent.
- Un mois ou une année « civile » n'ont pas de durée fixe : `a` est
  l'année julienne (365,25 jours) des astronomes.
