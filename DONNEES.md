# Données d'expériences en Fari

Fari traite les mesures d'une expérience du début à la fin : un
**tableau de mesures** (colonnes avec leurs unités et leurs incertitudes,
lu ou écrit en CSV), des **ajustements** de modèles pondérés par les
incertitudes (droites, polynômes, exponentielles, gaussiennes, sinusoïdes…
ou votre propre fonction), avec les incertitudes des paramètres, le χ² et
sa probabilité ; des **figures** avec barres d'erreur, résidus et échelles
logarithmiques ; les **statistiques** de mesures répétées (moyenne
pondérée, valeurs aberrantes, test de Student, intervalle de confiance) ;
et le **traitement de signaux** échantillonnés (dérivée, intégrale,
interpolation, lissage, spectre, pics, période).

Les incertitudes suivent partout, avec leurs corrélations : une vitesse
calculée à partir d'un tableau, ou une somme de deux paramètres ajustés,
a la bonne incertitude.

Les programmes de [`exemples/donnees/`](exemples/donnees/) montrent tout
cela en action. Les grandeurs, les unités et les incertitudes sont
décrites dans [SCIENCE.md](SCIENCE.md).

- [Premier aperçu](#premier-aperçu)
- [Tableaux de mesures](#tableaux-de-mesures)
- [Fichiers CSV](#fichiers-csv)
- [Lire et modifier un tableau](#lire-et-modifier-un-tableau)
- [Ajustements](#ajustements)
- [Votre propre modèle](#votre-propre-modèle)
- [Le résultat d'un ajustement](#le-résultat-dun-ajustement)
- [Le χ² : le modèle tient-il ?](#le-χ²--le-modèle-tient-il-)
- [Figures](#figures)
- [Statistiques de mesures](#statistiques-de-mesures)
- [Signaux échantillonnés](#signaux-échantillonnés)
- [Toutes les fonctions](#toutes-les-fonctions)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

Une bille lâchée sans vitesse : sa position est relevée toutes les
0,1 s, à 5 mm près. L'ajustement d'une parabole donne g.

```
quet t <- tableau({"t": [0, 0.1, 0.2, 0.3, 0.4, 0.5], "x": [0.002, 0.051, 0.193, 0.443, 0.781, 1.228]}, {"unites": {"t": "s", "x": "m"}, "incertitudes": {"x": 0.005}})
quet aj <- ajuster(t, "t", "x", "parabole")
dist aj.formule              # → x = 0.0026 − 0.028·t + 4.954·t²
dist 2 * aj.c2               # → (9.91 ± 0.16) m/s²
dist aj.chi2_reduit < 2      # → vrai
dist predire(aj, 0.6 s)      # → (1.7690 ± 0.0089) m
```

`dist aj` montre tout le résultat :

```texte
ajustement polynôme de degré 2 : x = c0 + c1·t + c2·t²   (6 points)
  c0 = (0.0026 ± 0.0045) m
  c1 = (-0.028 ± 0.043) m/s
  c2 = (4.954 ± 0.082) m/s²
  χ² = 1.057 pour 3 ddl (χ²/ddl = 0.3524, p = 0.7874) ; R² = 1
```

et `tracer_ajustement(aj)` dessine les mesures, leurs barres d'erreur et
la parabole.

## Tableaux de mesures

Un tableau se fait à partir de ses colonnes (un dictionnaire nom → liste)
ou de ses lignes (une liste de dictionnaires). Les valeurs sont des
nombres, des grandeurs (`2 s`, `1.5 kPa`) ou des mesures (`9.81 ± 0.02`) ;
`nul` laisse une case vide ; une colonne de textes sert d'étiquettes.

```
quet t <- tableau({"t": [0 s, 0.5 s, 1 s], "U": [0.0 V, 2.1 V, 3.9 V]})
dist t.colonnes              # → ["t", "U"]
dist t.lignes                # → 3
dist t.unites                # → {t: "s", U: "V"}
```

Les unités et les incertitudes peuvent aussi se donner à part, en
options : une incertitude pour toute la colonne, ou une par case.

```
quet t <- tableau({"m": [10, 20, 30], "L": [12.1, 14.0, 16.2]}, {"unites": {"m": "g", "L": "cm"}, "incertitudes": {"L": 0.1, "m": [0.1, 0.1, 0.2]}})
dist t["L"]                  # → [(12.1 ± 0.1) cm, (14.0 ± 0.1) cm, (16.2 ± 0.1) cm]
dist t["m"][3]               # → (30.0 ± 0.2) g
```

À partir de lignes, comme on les note pendant l'expérience :

```
quet t <- tableau([{"essai": "A", "T": 20 °C, "t": 31.5 s}, {"essai": "B", "T": 40 °C, "t": 18.2 s}])
dist t[2]                    # → {essai: "B", T: 40 °C, t: 18.2 s}
dist t["essai"]              # → ["A", "B"]
```

`dist t` affiche le tableau, aligné :

```
quet t <- tableau({"t": [0, 0.5, 1], "x": [0.00, 0.62, 1.19]}, {"unites": {"t": "s", "x": "m"}, "incertitudes": {"x": 0.02}})
dist t
```

```texte
t (s)   x (m)
0       0.00 ± 0.02
0.5     0.62 ± 0.02
1       1.19 ± 0.02
```

## Fichiers CSV

`lire_mesures(fichier)` lit un tableau CSV, comme l'enregistrent un
tableur, un logiciel d'acquisition ou un enregistreur :

- l'**unité** se met dans l'en-tête : `t (s)`, `x [mm]`, `v/(m/s)`, `T/K` ;
- une colonne d'**incertitudes** s'appelle `u(x)`, `Δx`, `delta x`,
  `incertitude x` ou `x_u` ; une case peut aussi s'écrire `1.23 ± 0.02` ;
- le **séparateur** (`;`, tabulation ou `,`) et la **virgule décimale**
  sont devinés ; les lignes qui commencent par `#` sont des commentaires ;
- une colonne qui n'a pas que des nombres est une colonne de texte.

```
ecrire("pendule.csv", "# pendule simple\nt (s);angle (°);u(angle) (°)\n0,00;10,0;0,5\n0,25;7,1;0,5\n0,50;0,2;0,5\n0,75;-7,0;0,5\n1,00;-9,9;0,5\n")
quet t <- lire_mesures("pendule.csv")
dist t.unites                # → {t: "s", angle: "°"}
dist t["angle"][2]           # → (7.1 ± 0.5)°
dist longueur(t)             # → 5
```

Les options de `lire_mesures` : `"separateur"`, `"virgule"` (vrai si les
décimales s'écrivent avec une virgule), `"unites"` (pour des en-têtes sans
unité) et `"incertitudes"` (une incertitude par colonne) :

```
ecrire("brut.csv", "t,U\n0,0.02\n1,1.98\n2,4.03\n")
quet t <- lire_mesures("brut.csv", {"unites": {"t": "s", "U": "V"}, "incertitudes": {"U": 0.05 V}})
dist t["U"][3]               # → (4.03 ± 0.05) V
```

`ecrire_mesures(t, fichier)` écrit le tableau, unités dans les en-têtes et
incertitudes dans des colonnes `u(…)`, de sorte que `lire_mesures` le
relise tel quel. Options : `"separateur"` et `"virgule"` (virgule
décimale ; le séparateur devient alors `;`). Un fichier `.tsv` est séparé
par des tabulations.

```
quet t <- tableau({"t": [0, 1], "x": [0.0, 2.5]}, {"unites": {"t": "s", "x": "m"}, "incertitudes": {"x": 0.1}})
ecrire_mesures(t, "sortie.csv")
dist lire("sortie.csv").supprimer_espaces()   # → t (s),x (m),u(x) (m) / 0,0,0.1 / 1,2.5,0.1
ecrire_mesures(t, "tableur.csv", {"virgule": vrai})
dist lire("tableur.csv").supprimer_espaces()  # → t (s);x (m);u(x) (m) / 0;0;0,1 / 1;2,5;0,1
```

## Lire et modifier un tableau

`t["x"]` (ou `colonne(t, "x")`, ou `t.x`) donne une colonne : une liste de
grandeurs, qui va partout où vont les listes (`moyenne`, `somme`,
`nuage`…). `t[2]` donne la deuxième ligne (un dictionnaire), `t[-1]` la
dernière. `por cadhuna ligne in t` parcourt les lignes.

```
quet t <- tableau({"L": [0.20, 0.40, 0.60], "T": [0.90, 1.27, 1.55]}, {"unites": {"L": "m", "T": "s"}})
dist moyenne(t["T"])         # → 1.24 s
dist t[-1]                   # → {L: 0.6 m, T: 1.55 s}
por cadhuna l in t
    dist 4 * pi^2 * l["L"] / l["T"]^2
ci fine
```

`ajouter_colonne(t, nom, valeurs)` ajoute une colonne calculée : une
liste, ou une fonction qui reçoit chaque ligne. Les incertitudes se
propagent case par case. `t["nom"] <- liste` fait de même.

```
quet t <- tableau({"L": [0.20, 0.40, 0.60], "T": [0.90, 1.27, 1.55]}, {"unites": {"L": "m", "T": "s"}, "incertitudes": {"T": 0.02, "L": 0.002}})
ajouter_colonne(t, "g", savir(l): returnar 4 * pi^2 * l["L"] / l["T"]^2)
dist t["g"][1] en m/s²       # → (9.75 ± 0.44) m/s²
dist moyenne_ponderee(t["g"]) # → (9.82 ± 0.18) m/s²
```

Pour modifier un tableau : `ajouter_ligne(t, ligne)` (dictionnaire ou
liste dans l'ordre des colonnes), `retirer_colonne(t, nom)`,
`renommer_colonne(t, ancien, nouveau)`. Ces fonctions changent le tableau
lui-même ; `t.copie()` en fait une copie indépendante.

```
quet t <- tableau()
ajouter_ligne(t, {"f": 100 Hz, "U": 2.0 V})
ajouter_ligne(t, {"f": 1 kHz, "U": 1.5 V})
dist t["f"]                  # → [100 Hz, 1000 Hz]
renommer_colonne(t, "U", "tension")
dist t.colonnes              # → ["f", "tension"]
```

Sans toucher au tableau, ces fonctions en rendent un nouveau :
`trier(t, colonne)` (décroissant avec un troisième argument `vrai`),
`filtrer(t, fonction)` (les lignes pour lesquelles la fonction est vraie)
et `sans_lignes(t, numéros)`.

```
quet t <- tableau({"x": [3, 1, 2], "y": [30, 10, 20]})
dist trier(t, "x")["y"]                          # → [10.0, 20.0, 30.0]
dist trier(t, "x", vrai)["y"]                    # → [30.0, 20.0, 10.0]
dist filtrer(t, savir(l): returnar l["x"] >= 2)["y"]   # → [30.0, 20.0]
dist sans_lignes(t, [1])["x"]                    # → [1.0, 2.0]
```

## Ajustements

`ajuster(xs, ys, modele, options)` — ou `ajuster(t, "x", "y", modele,
options)` sur un tableau — cherche les paramètres du modèle qui passent au
mieux par les points : moindres carrés pondérés par les incertitudes des
y (`1/u²`), par la méthode de Levenberg-Marquardt pour les modèles non
linéaires (des valeurs de départ sont trouvées seules).

| Modèle | Noms | Formule |
|---|---|---|
| affine (par défaut) | `"affine"`, `"droite"` | y = a·x + b |
| linéaire | `"lineaire"`, `"proportionnel"` | y = a·x |
| polynôme | `"parabole"`, `"cubique"`, `"polynome4"`… | y = c0 + c1·x + c2·x² + … |
| exponentielle | `"exponentielle"` | y = a·exp(b·x) |
| décroissance | `"decroissance"`, `"relaxation"` | y = a·exp(−x/tau) + c |
| puissance | `"puissance"` | y = a·x^b |
| logarithme | `"logarithme"` | y = a·ln(x) + b |
| gaussienne | `"gauss"`, `"gaussienne"` | y = A·exp(−(x − mu)²/(2·sigma²)) |
| lorentzienne | `"lorentz"`, `"resonance"` | y = A/(1 + ((x − x0)/gamma)²) |
| sinusoïde | `"sinus"`, `"sinusoide"` | y = A·sin(omega·x + phi) + c |
| logistique | `"logistique"`, `"sigmoide"` | y = K/(1 + exp(−r·(x − x0))) |

Les paramètres ont leurs unités, tirées de celles des données : la pente
d'une tension en fonction d'un courant est en V/A, le `tau` d'une
décroissance en secondes.

```
quet I <- [0.010 A, 0.020 A, 0.030 A, 0.040 A]
quet U <- [1.02 ± 0.02 V, 1.97 ± 0.02 V, 3.01 ± 0.02 V, 4.00 ± 0.02 V]
quet aj <- ajuster(I, U, "lineaire")
dist aj.a                    # → (99.97 ± 0.37) V/A
dist aj.a en Ω               # → (99.97 ± 0.37) Ω
```

Les **incertitudes** des y viennent des mesures (`1.02 ± 0.02 V`) ou de
l'option `"incertitudes"` (une valeur pour tous les points, ou une liste).
Avec des incertitudes sur les x aussi (mesures, ou option
`"incertitudes_x"`), Fari les compte par la méthode de la variance
effective : chacune pèse selon la pente du modèle à cet endroit.

```
quet x <- [1, 2, 3, 4, 5]
quet y <- [2.9, 5.1, 7.2, 9.0, 11.1]
dist ajuster(x, y, "affine", {"incertitudes": 0.1}).formule                          # → y = 2.030·x + 0.97
dist ajuster(x, y, "affine", {"incertitudes": 0.1, "incertitudes_x": 0.05}).a        # → 2.030 ± 0.045
```

Sans aucune incertitude, celles des paramètres sont tirées de la
dispersion des points autour du modèle (comme la régression linéaire
habituelle) :

```
quet aj <- ajuster([1, 2, 3, 4, 5], [2.9, 5.1, 7.2, 9.0, 11.1])
dist aj.a                    # → 2.030 ± 0.038
dist aj.incertitudes_estimees # → vrai
```

Les modèles non linéaires :

```
quet t <- [0, 1, 2, 3, 4, 5, 6]
quet T <- [80.0, 61.2, 47.5, 38.1, 31.3, 26.6, 23.3]
quet aj <- ajuster(t, T, "decroissance", {"incertitudes": 0.3})
dist aj.formule              # → y = 64.93·exp(−x/2.886) + 15.13
dist aj.tau                  # → 2.886 ± 0.066
```

L'option `"entre"` ne garde que les points dont x est dans un intervalle ;
`"depart"` donne des valeurs de départ (dictionnaire nom → valeur, ou
liste dans l'ordre des paramètres) quand l'ajustement ne trouve pas seul.

```
quet x <- [1, 2, 3, 4, 5, 6, 7, 8]
quet y <- [2.1, 3.9, 6.0, 8.1, 9.9, 11.0, 11.5, 11.8]
dist ajuster(x, y, "affine", {"entre": [1, 5]}).formule          # → y = 1.980·x + 0.06
dist ajuster(x, y, "logistique", {"depart": {"K": 12, "r": 1, "x0": 4}}).K   # → 12.095 ± 0.063
```

## Votre propre modèle

Une **fonction Fari** : le premier paramètre est la variable, les suivants
les paramètres à ajuster (leurs noms servent dans le résultat).

```
savir passe_bas(f, fc)
    returnar 1 / racine(1 + (f / fc)^2)
ci fine
quet f <- [10, 100, 1000, 10000, 100000]
quet G <- [0.995, 0.951, 0.553, 0.071, 0.0072]
quet aj <- ajuster(f, G, passe_bas, {"depart": {"fc": 1000}, "unites": {"fc": "Hz"}})
dist aj.fc                   # → (661 ± 33) Hz
```

Une **expression** : la variable est `x` (l'option `"variable"` en choisit
une autre), les autres inconnues sont les paramètres.

```
symboles x, a, k
quet aj <- ajuster([0, 1, 2, 3, 4], [1.0, 2.7, 7.4, 20.1, 54.6], a * exp(k * x))
dist aj.k                    # → 0.99962 ± 0.00053
dist aj.noms                 # → ["a", "k"]
```

L'option `"unites"` donne les unités des paramètres d'un modèle à vous
(nom → unité).

## Le résultat d'un ajustement

| Attribut | Contenu |
|---|---|
| `aj.a`, `aj["a"]`, `aj[1]` | un paramètre : mesure avec son unité |
| `aj.parametres` | dictionnaire nom → paramètre |
| `aj.noms`, `aj.valeurs`, `aj.incertitudes` | listes |
| `aj.formule`, `aj.formule_generale` | formule avec les valeurs, ou les noms |
| `aj.chi2`, `aj.ddl`, `aj.chi2_reduit`, `aj.p_valeur` | χ², degrés de liberté, χ²/ddl, probabilité |
| `aj.r2` | coefficient de détermination R² |
| `aj.residus`, `aj.residus_normalises` | y − modèle (mesures), et divisés par leur incertitude |
| `aj.covariance`, `aj.correlation` | matrices (unités affichées) |
| `aj.verdict` | ce que dit le χ², en une phrase |
| `aj.x`, `aj.y`, `aj.n`, `aj.modele`, `aj.iterations` | les données et le modèle |

Les paramètres sont **corrélés** (la pente et l'ordonnée à l'origine
d'une droite le sont presque toujours) : Fari garde cette corrélation, et
les calculs faits avec plusieurs paramètres ont la bonne incertitude.

```
quet aj <- ajuster([1, 2, 3, 4, 5], [2.9, 5.1, 7.2, 9.0, 11.1], "affine", {"incertitudes": 0.1})
dist aj.correlation[1][2]    # → -0.9045340337
dist aj.a + aj.b             # → 3.000 ± 0.077
dist predire(aj, 1)          # → 3.000 ± 0.077
```

`predire(aj, x)` donne la valeur du modèle en x (nombre, grandeur ou
liste), avec l'incertitude qui vient des paramètres (et de x, si c'est une
mesure) :

```
quet aj <- ajuster([0 s, 1 s, 2 s, 3 s], [0.1 ± 0.1 m, 2.0 ± 0.1 m, 4.1 ± 0.1 m, 5.9 ± 0.1 m])
dist predire(aj, 2.5 s)      # → (4.975 ± 0.067) m
dist predire(aj, [4 s, 5 s]) # → [(7.90 ± 0.12) m, (9.85 ± 0.16) m]
```

## Le χ² : le modèle tient-il ?

Avec des incertitudes, χ² = Σ ((y − modèle)/u)². Si le modèle est bon et
les incertitudes justes, χ² vaut environ le nombre de degrés de liberté
(points moins paramètres) : χ²/ddl ≈ 1. `aj.p_valeur` est la probabilité
d'un χ² au moins aussi grand par le seul hasard des mesures.

- p très petite (< 0,05) : le modèle ne colle pas, ou les incertitudes
  sont sous-estimées ;
- p très proche de 1 : les incertitudes sont sans doute surestimées ;
- entre les deux : le modèle est compatible avec les mesures.

```
quet x <- [1, 2, 3, 4, 5, 6]
quet y <- [1.1, 3.9, 9.2, 15.8, 25.1, 36.0]
quet droite <- ajuster(x, y, "affine", {"incertitudes": 0.3})
quet parabole <- ajuster(x, y, "parabole", {"incertitudes": 0.3})
dist droite.p_valeur < 0.05  # → vrai
dist droite.verdict          # → χ² trop grand : le modèle ne décrit pas les mesures, ou les incertitudes sont sous-estimées
dist parabole.verdict        # → modèle compatible avec les mesures et leurs incertitudes
```

Les **résidus** le montrent aussi : `tracer_residus(aj)` les dessine avec
leurs barres d'erreur ; ils doivent se répartir au hasard autour de zéro.

## Figures

`tracer_ajustement(aj, options)` dessine les mesures avec leurs barres
d'erreur et la courbe du modèle (la formule en légende) ;
`tracer_residus(aj, options)` les résidus ; `tracer_mesures(t, "x", "y",
options)` (ou `tracer_mesures(xs, ys, options)`) les seules mesures. Les
axes sont nommés d'après les colonnes et leurs unités : « t (s) ».

Les options sont celles des figures de Fari (`"titre"`, `"fichier"`,
`"taille"`, `"x"`, `"y"`, `"grille"`, `"legende"`, `"etiquette_x"`…),
plus :

| Option | Effet |
|---|---|
| `"echelle_x"`, `"echelle_y"` | `"log"` : axe logarithmique |
| `"bande"` | vrai : bande ± 1 incertitude autour du modèle (`tracer_ajustement`) |
| `"normalises"` | vrai : résidus divisés par leur incertitude (`tracer_residus`) |
| `"relier"` | vrai : relie les mesures (`tracer_mesures`) |
| `"couleur"`, `"nom"` | couleur et légende des mesures |

```
quet aj <- ajuster([0, 1, 2, 3, 4, 5], [10.0, 6.1, 3.6, 2.2, 1.4, 0.8], "exponentielle", {"incertitudes": 0.1})
dist tracer_ajustement(aj, {"fichier": "ajustement.svg", "titre": "Décharge", "bande": vrai})   # → ajustement.svg
dist tracer_ajustement(aj, {"fichier": "log.png", "echelle_y": "log"})                        # → log.png
dist tracer_residus(aj, {"fichier": "residus.svg", "normalises": vrai})                       # → residus.svg
```

Sans `"fichier"`, la figure s'ouvre dans une fenêtre. Pour mettre
plusieurs ajustements sur une même figure : `figure(options)`, puis
`courbe_ajustement(aj)` pour chacun, puis `afficher_figure()` ou
`enregistrer_figure(fichier)`.

```
quet a1 <- ajuster([1, 2, 3], [2.0, 4.1, 5.9], "lineaire", {"incertitudes": 0.1})
quet a2 <- ajuster([1, 2, 3], [1.0, 2.1, 2.9], "lineaire", {"incertitudes": 0.1})
figure({"titre": "Deux ressorts"})
courbe_ajustement(a1, {"nom": "ressort 1"})
courbe_ajustement(a2, {"nom": "ressort 2"})
dist enregistrer_figure("ressorts.svg")    # → ressorts.svg
```

`nuage` aussi accepte des grandeurs et des mesures : les barres d'erreur
viennent des incertitudes (ou des options `"erreurs_y"`, `"erreurs_x"`),
les unités nomment les axes, et les échelles logarithmiques valent pour
toutes les figures.

```
figure({"echelle_y": "log"})
nuage([1 s, 2 s, 3 s, 4 s], [2.0 ± 0.3 m, 7.4 ± 0.8 m, 20 ± 3 m, 55 ± 6 m])
dist enregistrer_figure("nuage.svg")       # → nuage.svg
```

## Statistiques de mesures

`resume(mesures)` résume une série : nombre, moyenne, écart type (n − 1),
incertitude-type de la moyenne (s/√n), la mesure `moyenne ± s/√n`,
médiane, quartiles, extrêmes. Sur un tableau, `resume(t)` résume chaque
colonne de nombres.

```
quet g <- [9.79 m/s², 9.83 m/s², 9.81 m/s², 9.78 m/s², 9.82 m/s²]
quet r <- resume(g)
dist r["mesure"]             # → (9.8060 ± 0.0093) m/s²
dist r["ecart_type"]         # → 0.0207364413533 m/s²
dist r["mediane"]            # → 9.81 m/s²
dist intervalle_confiance(g, 0.95)    # → [9.78025230732 m/s², 9.83174769268 m/s²]
```

`moyenne_ponderee(mesures)` pondère chaque mesure par 1/u² (les plus
précises comptent le plus) ; `moyenne_ponderee(valeurs, incertitudes)`
aussi. L'option `"birge"` agrandit l'incertitude quand les mesures se
dispersent plus que leurs incertitudes ne le permettent (χ²/ddl > 1).

```
dist moyenne_ponderee([9.81 ± 0.02 m/s², 9.79 ± 0.01 m/s², 9.84 ± 0.05 m/s²])    # → (9.7954 ± 0.0088) m/s²
dist moyenne_ponderee([10.0, 12.0], [1, 1])                                       # → 11.00 ± 0.71
dist moyenne_ponderee([10.0 ± 0.1, 12.0 ± 0.1], {"birge": vrai})                  # → 11 ± 1
```

`valeurs_aberrantes(mesures, methode)` donne les numéros des valeurs
suspectes ; `sans_aberrantes(mesures, methode)` la série (ou le tableau)
sans elles. Méthodes : `"grubbs"` (par défaut, au risque de 5 % ;
option `"seuil"`), `"chauvenet"`, `"tukey"` (hors de Q1 − 1,5·EI,
Q3 + 1,5·EI).

```
quet v <- [10.1, 10.3, 9.9, 10.0, 10.2, 13.5]
dist valeurs_aberrantes(v)               # → [6]
dist valeurs_aberrantes(v, "chauvenet")  # → [6]
dist sans_aberrantes(v)                  # → [10.1, 10.3, 9.9, 10.0, 10.2]
```

`test_student(a, b)` compare les moyennes de deux séries (test de Welch) ;
`{"apparie": vrai}` pour des mesures appariées (avant/après sur les
mêmes objets) ; `test_student(a, valeur)` compare une moyenne à une valeur
attendue. Le résultat : `t`, `ddl`, `p` (bilatérale), `significatif`
(p < 5 %, option `"seuil"`) et une `conclusion`.

```
quet avant <- [5.1, 4.9, 5.3, 5.2]
quet apres <- [4.1, 4.4, 4.0, 4.3]
dist test_student(avant, apres)["conclusion"]                     # → différence significative (p = 0.0003193 < 0.05)
dist test_student(avant, apres, {"apparie": vrai})["p"] < 0.05     # → vrai
dist test_student([9.79, 9.83, 9.81, 9.78, 9.82], 9.81)["significatif"]   # → faux
```

## Signaux échantillonnés

Ces fonctions prennent les instants et les valeurs (`(ts, ys)`, ou
`(t, "t", "y")` sur un tableau) ; les x doivent croître. Les incertitudes
et les unités suivent.

`deriver_donnees` donne la dérivée en chaque point (formule à trois
points, exacte sur les paraboles), `integrer_donnees` l'intégrale cumulée
(trapèzes) et `aire_sous_courbe` l'intégrale totale.

```
quet t <- [0 s, 1 s, 2 s, 3 s, 4 s]
quet x <- [0.0 ± 0.1 m, 1.1 ± 0.1 m, 3.9 ± 0.1 m, 9.1 ± 0.1 m, 16.0 ± 0.1 m]
dist deriver_donnees(t, x)               # → [(1.10 ± 0.14) m/s, (1.950 ± 0.071) m/s, (4.000 ± 0.071) m/s, (6.050 ± 0.071) m/s, (6.90 ± 0.14) m/s]
quet v <- [0 m/s, 2 m/s, 4 m/s, 6 m/s, 8 m/s]
dist integrer_donnees(t, v)              # → [0 m, 1 m, 4 m, 9 m, 16 m]
dist aire_sous_courbe(t, v)              # → 16 m
```

`interpoler_donnees(xs, ys, x, methode)` lit la valeur entre deux
mesures : `"lineaire"` (par défaut) ou `"spline"` (spline cubique
naturelle). x peut être une liste.

```
quet T <- [0 °C, 20 °C, 40 °C, 60 °C]
quet rho <- [999.8, 998.2, 992.2, 983.2]
dist interpoler_donnees(T, rho, 30 °C)               # → 995.2
dist interpoler_donnees(T, rho, 30 °C, "spline")     # → 995.755
```

`lisser(ys, options)` réduit le bruit : `"methode"` vaut `"moyenne"`
(moyenne glissante, par défaut), `"mediane"` (supprime les points isolés)
ou `"savitzky_golay"` (garde la forme des pics ; option `"degre"`) ;
`"fenetre"` est le nombre impair de points (5 par défaut).

```
dist lisser([1, 2, 30, 4, 5, 6, 7], {"methode": "mediane", "fenetre": 3})   # → [2.0, 2.0, 4.0, 5.0, 5.0, 6.0, 7.0]
dist lisser([0, 1.4, 3.6, 9.5, 15.6, 25.3, 35.8], {"methode": "savitzky_golay"})   # → [0.0314285714, 1.1542857143, 4.1485714286, 8.9085714286, 16.1314285714, 25.0657142857, 35.8285714286]
```

`spectre(ts, ys)` (ou `spectre(ys, pas)`) calcule le spectre d'amplitude
(fenêtre de Hann ; `{"fenetre": "rectangulaire"}` sinon) : un
dictionnaire avec `frequences`, `amplitudes`, et la fréquence et
l'amplitude du pic principal. `frequence_dominante` donne seulement
celle-ci. `pics(xs, ys, options)` trouve les maxima nets (option
`"proeminence"` : de combien un pic dépasse ses voisins ; `"nombre"` :
les plus grands seulement).

```
quet ts <- []
quet ys <- []
de k <- 0 jusques a 199
    ts.ajouter(k * 0.01 s)
    ys.ajouter(3 * sin(2 * pi * 12.5 * k * 0.01) + 0.5 * sin(2 * pi * 30 * k * 0.01))
ci fine
quet s <- spectre(ts, ys)
dist s["frequence"]          # → 12.5000022461 Hz
dist s["amplitude"] > 2.9    # → vrai
quet p <- pics(s["frequences"], s["amplitudes"], {"nombre": 2})
dist longueur(p)             # → 2
```

`periode_signal(ts, ys)` mesure la période d'un signal à partir de ses
passages par le milieu de son étendue (avec une marge contre le bruit),
`frequence_signal` sa fréquence ; avec plusieurs périodes, le résultat est
une mesure (moyenne ± écart type/√n).

```
quet ts <- []
quet ys <- []
de k <- 0 jusques a 300
    ts.ajouter(k * 0.02 s)
    ys.ajouter(10 * cos(2 * pi * k * 0.02 / 1.6))
ci fine
dist periode_signal(ts, ys)          # → 1.6 s
dist frequence_signal(ts, ys)        # → 0.625 Hz
```

## Toutes les fonctions

| Fonction | Rôle |
|---|---|
| `tableau(colonnes ou lignes, options)` | tableau de mesures (`"unites"`, `"incertitudes"`) |
| `lire_mesures(fichier, options)` | lit un CSV |
| `ecrire_mesures(t, fichier, options)` | écrit un CSV |
| `colonne(t, nom)`, `colonnes(t)`, `longueur(t)` | une colonne, les noms, le nombre de lignes |
| `ajouter_colonne(t, nom, valeurs ou fonction, options)` | ajoute une colonne calculée |
| `ajouter_ligne(t, ligne)` | ajoute une ligne |
| `retirer_colonne(t, nom)`, `renommer_colonne(t, ancien, nouveau)` | modifient le tableau |
| `trier(t, colonne, décroissant)`, `filtrer(t, f)`, `sans_lignes(t, numéros)` | nouveaux tableaux |
| `ajuster(xs, ys, modèle, options)` | ajustement (`"incertitudes"`, `"incertitudes_x"`, `"depart"`, `"entre"`, `"unites"`, `"variable"`, `"parametres"`) |
| `predire(aj, x)` | valeur du modèle, avec son incertitude |
| `tracer_ajustement(aj, options)`, `courbe_ajustement(aj, options)` | figure de l'ajustement |
| `tracer_residus(aj, options)`, `tracer_mesures(xs, ys, options)` | résidus, mesures |
| `resume(mesures)` | statistiques d'une série |
| `moyenne_ponderee(mesures)` | moyenne pondérée par 1/u² |
| `valeurs_aberrantes(mesures, méthode)`, `sans_aberrantes(…)` | Grubbs, Chauvenet, Tukey |
| `test_student(a, b ou valeur, options)` | test de Student |
| `intervalle_confiance(mesures, niveau)` | intervalle de la moyenne |
| `deriver_donnees`, `integrer_donnees`, `aire_sous_courbe` | dérivée, intégrale |
| `interpoler_donnees(xs, ys, x, méthode)` | interpolation linéaire ou spline |
| `lisser(ys, options)` | moyenne glissante, médiane, Savitzky-Golay |
| `spectre`, `frequence_dominante`, `pics` | analyse en fréquences |
| `periode_signal`, `frequence_signal` | période d'un signal |

Les erreurs disent ce qui manque :

```
dist ajuster([1, 2], [1, 2, 3])                 # → ✦ ajuster : 2 x pour 3 y : il en faut autant
dist ajuster([1, 2, 3], [1, 2, 3], "parabol")   # → ✦ ajuster : modèle « parabol » inconnu
dist lisser([1, 2, 3], {"fenetre": 4})          # → ✦ lisser : la fenêtre doit être un nombre impair
dist deriver_donnees([1, 3, 2], [1, 2, 3])      # → ✦ deriver_donnees : les x doivent croître
```

## Bon à savoir

- Un tableau se **modifie sur place** (`ajouter_colonne`, `t["v"] <- …`) :
  deux noms pour le même tableau voient les mêmes changements ;
  `t.copie()` en fait un autre.
- Dans une colonne, toutes les valeurs sont **converties dans l'unité de
  la première** grandeur (`[1 m, 50 cm]` devient `[1 m, 0.5 m]`) ; un
  nombre sans unité y est pris dans cette unité ; des dimensions
  différentes sont une erreur.
- Une **case vide** (`nul`, ou rien dans le CSV) est écartée des
  ajustements, statistiques et signaux.
- Le modèle `"puissance"` (a·x^b) n'a d'unité pour a que si x n'en a pas.
- Un ajustement non linéaire peut tomber sur un minimum qui n'est pas le
  bon : `tracer_ajustement` le montre aussitôt, et l'option `"depart"`
  y remédie.
- Les **paramètres d'un ajustement** sont des mesures corrélées : les
  combiner (`aj.a + aj.b`, `predire`) donne la bonne incertitude ; les
  recopier à la main (`2.03 ± 0.03`) perdrait la corrélation.
- Les numéros de ligne commencent à 1, comme ceux des listes de Fari.
