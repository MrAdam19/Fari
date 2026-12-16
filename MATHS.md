# Mathématiques en Fari

Fari calcule juste : des entiers sans limite de taille, des fractions et des
racines exactes, des expressions à inconnues que l'on développe, dérive,
intègre et résout, des matrices, des probabilités, et des courbes que l'on
explore à la souris. On l'écrit comme au tableau : `2x² - 3x + 1`, `√2`,
`½`, `n!`, `|x|`, `x ≤ 3`.

Les programmes de [`exemples/maths/`](exemples/maths/) montrent tout cela en
action.

- [Premier aperçu](#premier-aperçu)
- [Nombres exacts](#nombres-exacts)
- [Écrire comme en maths](#écrire-comme-en-maths)
- [Calcul formel](#calcul-formel)
- [Équations](#équations)
- [Inéquations et intervalles](#inéquations-et-intervalles)
- [Matrices et vecteurs](#matrices-et-vecteurs)
- [Arithmétique et dénombrement](#arithmétique-et-dénombrement)
- [Analyse numérique](#analyse-numérique)
- [Probabilités et statistiques](#probabilités-et-statistiques)
- [Courbes](#courbes)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
symboles x
dist ½ + ⅓                        # → 5/6
dist √12                          # → 2√3
dist 2 ** 100                     # → 1267650600228229401496703205376
dist factoriser(x² - 5x + 6)      # → (x - 2)(x - 3)
dist deriver(x³·sin(x), x)        # → x²(x·cos(x) + 3sin(x))
dist integrale(x², x, 0, 1)       # → 1/3
dist resoudre(x² - 5x + 6 == 0)   # → [2, 3]
dist resoudre(x² < 4, x)          # → ]-2 ; 2[
dist det(matrice([[2, 1], [1, 3]]))   # → 5
```

Et une courbe dans une fenêtre que l'on zoome à la molette :

```
symboles x
tracer(sin(x)/x, -20, 20)
```

## Nombres exacts

### Entiers sans limite

Un entier grandit autant qu'il faut ; son type reste `entier`.

```
dist 2 ** 100                     # → 1267650600228229401496703205376
dist 30!                          # → 265252859812191058636308480000000
dist 9223372036854775807 + 1      # → 9223372036854775808
dist fibonacci(100)               # → 354224848179261915075
dist 0xFF + 0b1010 + 0o17         # → 280
dist 1_000_000 + 1                # → 1000001
```

### Fractions

La division `/` reste décimale, comme avant : `7 / 2` vaut `3.5`. Les
fractions exactes s'écrivent avec `fraction(n, d)` ou les caractères
fractions (`½ ⅓ ¼ ⅔ ¾ ⅕ …`, aussi après un entier : `2¾`), et le restent
dans les calculs entre nombres exacts. Un nombre décimal rend le résultat
décimal.

```
dist 1 / 3                        # → 0.3333333333
dist fraction(1, 3)               # → 1/3
dist ½ + ⅓ + ¼                    # → 13/12
dist 2¾ * 4                       # → 11
dist fraction(6, 4)               # → 3/2
dist ½ ** 3                       # → 1/8
dist ½ + 0.25                     # → 0.75
dist numerateur(⅔)                # → 2
dist exact(0.75)                  # → 3/4
dist approx(⅓)                    # → 0.3333333333
```

### Racines et constantes

`√`, `∛` et `∜` simplifient exactement ; `π`, `e` et `i` sont des
constantes exactes. `sqrt` et `racine` restent décimales.

```
dist √8                           # → 2√2
dist √12 + √27                    # → 5√3
dist ∛54                          # → 3∛2
dist sqrt(2)                      # → 1.4142135624
dist sin(π/6)                     # → 1/2
dist cos(π/4)                     # → √2/2
dist ln(e³)                       # → 3
dist 2π                           # → 2π
```

`approx(x)` donne la valeur décimale ; `approx(x, n)` donne les `n` premiers
chiffres, calculés exactement (jusqu'à 20 000) :

```
dist approx(π)                    # → 3.1415926536
dist approx(π, 30)                # → 3.14159265358979323846264338328
dist approx(√2, 20)               # → 1.4142135623730950488
```

### Complexes

```
dist (1 + 2i)(3 - i)              # → 5 + 5i
dist i²                           # → -1
dist e^(i·π)                      # → -1
dist √-4                          # → 2i
dist module(3 + 4i)               # → 5
dist arg(1 + i)                   # → π/4
dist conj(2 - 3i)                 # → 2 + 3i
dist polaire(2, π/3)              # → 1 + √3·i
dist forme_polaire(1 + i)         # → [√2, π/4]
```

Aussi : `re`, `im`, `complexe(a, b)`.

### Types

`type()` donne `entier`, `fraction`, `complexe`, `expression` (`x² + 1`,
mais aussi `√2` ou `π`), `equation`, `inequation`, `matrice`, `vecteur`,
`intervalle`. Pour tester qu'une valeur est un nombre, quel qu'il soit :
`est_nombre(v)`.

## Écrire comme en maths

| Écriture | Sens |
|---|---|
| `2x`, `3(x + 1)`, `(x + 1)(x - 1)`, `2πr` | produit implicite |
| `x²`, `x⁻¹`, `x^2` | puissances (`^` comme `**`) |
| `√x`, `∛x`, `∜x` | racines |
| `½`, `⅓`, `¾`, `2¾` | fractions exactes |
| `n!` | factorielle |
| `\|x\|`, `⌊x⌋`, `⌈x⌉` | valeur absolue, partie entière, entier supérieur |
| `30°` | degrés (convertis en radians) |
| `×`, `·`, `÷`, `−` | produit, produit, division, moins |
| `≤`, `≥`, `≠` | comparaisons |
| `∈`, `∉` | appartenance (`in`, `non in`) |
| `∧`, `∨`, `¬` | `et`, `ou`, `non` |
| `π`, `e`, `i`, `∞` | constantes |
| `Aᵀ`, `A⁻¹` | transposée, inverse |
| `sin²(x)`, `sin⁻¹(x)` | `sin(x)²`, `asin(x)` |
| `∑`, `∏`, `∫` | `somme`, `produit`, `integrale` |

```
quet x <- 3
dist 2x² - 3x + 1                 # → 10
dist |x - 10|                     # → 7
dist 5!                           # → 120
dist sin(30°)                     # → 1/2
dist x ≤ 3 ∧ x ≠ 4                # → vrai
dist x ∈ [1, 2, 3]                # → vrai
dist 2^3^2                        # → 512
```

Deux règles à connaître :

- le produit implicite passe avant la division : `1/2x` vaut `1/(2x)` ;
- `f(x)(y)` appelle le résultat de `f(x)`, mais `(a + b)(c)` est un
  produit.

Le produit implicite demande que `x` existe : avec `x` ni variable ni
inconnue, `2x` donne « Variable 'x' inconnue ».

## Calcul formel

### Inconnues et expressions

`symboles x, y` crée des inconnues (aussi `symbole`, `inconnues`,
`inconnue`). Un calcul qui les contient donne une expression, simplifiée
au fil de l'eau. Une expression s'appelle comme une fonction.

```
symboles x
quet f <- x² + 1
dist f                            # → x² + 1
dist f(3)                         # → 10
dist f(½)                         # → 5/4
dist f(x + 1)                     # → (x + 1)² + 1
dist developper(f(x + 1))         # → x² + 2x + 2
dist substituer(f, x, 2)          # → 5
dist evaluer(f, {"x": 0.5})       # → 1.25
```

Une fonction Fari se prête aussi au calcul exact quand elle n'utilise que
des opérations mathématiques :

```
symboles x
savir g(t):
    returnar t³ - t
ci fine
dist deriver(g, x)                # → 3x² - 1
dist integrer(g, x)               # → x⁴/4 - x²/2
```

### Transformer

```
symboles x, a, b
dist developper((x + 1)³)         # → x³ + 3x² + 3x + 1
dist developper((a + b)²)         # → a² + 2a·b + b²
dist factoriser(x⁴ - 1)           # → (x - 1)(x + 1)(x² + 1)
dist factoriser(a² - b²)          # → (a - b)(a + b)
dist simplifier(sin(x)² + cos(x)²)    # → 1
dist simplifier((x² - 1)/(x - 1))     # → x + 1
dist elements_simples(1/(x² - 1))     # → 1/(2(x - 1)) - 1/(2(x + 1))
dist coefficients(3x² - 2x + 7, x)    # → [7, -2, 3]
dist degre(x³ + x)                # → 3
dist division_euclidienne(x³ + 1, x + 1)   # → [x² - x + 1, 0]
dist latex((x² + 1)/(x - 1))      # → \frac{x^{2} + 1}{x - 1}
```

Aussi : `reduire_au_meme_denominateur`, `racines(p)` (toutes, complexes
comprises), `variables(e)`, `interpolation(xs, ys)` (polynôme de Lagrange).

### Dériver et intégrer

```
symboles x
dist deriver(x³ - 3x + 1, x)      # → 3x² - 3
dist deriver(x³, x, 2)            # → 6x
dist deriver(ln(x)/x, x)          # → (1 - ln(x))/x²
dist integrer(x·e^x, x)           # → (x - 1)·e^x
dist integrer(1/(x² + 1), x)      # → atan(x)
dist integrer(1/x, x)             # → ln(|x|)
dist integrale(x², x, 0, 1)       # → 1/3
dist integrale(sin(x), x, 0, π)   # → 2
dist integrale(e^(-x), x, 0, ∞)   # → 1
dist tangente_courbe(x³ - 3x + 1, x, 0)   # → 1 - 3x
```

Quand il n'y a pas de primitive exacte, `integrale` donne une valeur
approchée.

### Limites, développements, sommes

```
symboles x, n, k
dist limite(sin(x)/x, x, 0)               # → 1
dist limite((1 + 1/n)^n, n, ∞)            # → e
dist limite(1/x, x, 0, "+")               # → ∞
dist limite(1/x, x, 0, "-")               # → -∞
dist taylor(e^x, x, 0, 3)                 # → x³/6 + x²/2 + x + 1
dist taylor(sin(x), 5)                    # → x⁵/120 - x³/6 + x
dist factoriser(somme(k², k, 1, n))       # → n·(n + 1)(2n + 1)/6
dist somme(1/k², k, 1, ∞)                 # → π²/6
dist somme(1/2^k, k, 0, ∞)                # → 2
```

`somme(liste)` et `produit(liste)` gardent leur sens ; `produit(e, k, a, b)`
fait un produit indexé.

## Équations

Avec une inconnue, `==` construit une équation au lieu de comparer.
`resoudre` en donne les solutions réelles, exactes autant que possible.

```
symboles x, y
dist x² - 1 == 0                          # → x² - 1 = 0
dist resoudre(x² - 5x + 6 == 0, x)        # → [2, 3]
dist resoudre(x³ == 2, x)                 # → [∛2]
dist resoudre(e^x == 3, x)                # → [ln(3)]
dist resoudre(x² + 1 == 0, x)             # → []
dist resoudre(x² + 1 == 0, x, {"complexes": vrai})    # → [-i, i]
dist resoudre([x + y == 3, x - y == 1], [x, y])       # → [{x: 2, y: 1}]
```

- L'inconnue peut être omise quand il n'y en a qu'une.
- Faute de formule, les solutions sont cherchées numériquement (entre -100
  et 100) et données en décimal.
- Pour une équation trigonométrique, `resoudre` donne une solution par
  branche (`sin(x) == 0` → `[0, π]`) ; les autres s'en déduisent en
  ajoutant des multiples de la période.
- `membre_gauche(eq)`, `membre_droit(eq)` ; `equation(g, d)` construit
  `g = d`. Dans un `si`, une équation est vraie si ses deux membres sont
  identiques.

## Inéquations et intervalles

Avec une inconnue, `<`, `≤`, `>`, `≥` construisent une inéquation ;
`resoudre` en donne l'ensemble des solutions, une union d'intervalles.

```
symboles x
dist resoudre(x² < 4, x)                  # → ]-2 ; 2[
dist resoudre(x² - 5x + 6 ≥ 0, x)         # → ]-∞ ; 2] ∪ [3 ; +∞[
dist resoudre((x - 1)/(x + 2) ≤ 0, x)     # → ]-2 ; 1]
dist resoudre(ln(x) < 1, x)               # → ]0 ; e[
dist resoudre(√(x - 1) ≥ 2, x)            # → [5 ; +∞[
dist resoudre(|x - 1| < 2, x)             # → ]-1 ; 3[
dist resoudre(x² > 0, x)                  # → ℝ ∖ {0}
dist resoudre(x² + 1 > 0, x)              # → ℝ
dist resoudre([x > 0, x² < 9], x)         # → ]0 ; 3[
```

Le domaine de définition est pris en compte (`ln`, racines, quotients). Une
liste d'inéquations donne leurs solutions communes.

Un intervalle est une valeur : on teste l'appartenance avec `∈` (ou `in`),
on en construit avec `intervalle(a, b, crochets)` ou `intervalle_reel(a, b)`
(fermé), on les combine. Sans crochets, `intervalle(a, b)` reste la plage
d'entiers `[a, a + 1, …, b - 1]` d'avant.

```
symboles x
quet I <- resoudre(x² ≤ 4, x)
dist 1.5 ∈ I                              # → vrai
dist √5 ∈ I                               # → faux
dist intervalle_reel(0, 1)                # → [0 ; 1]
dist intervalle(0, 1, "[[")               # → [0 ; 1[
dist intervalle(-∞, 2, "]]")              # → ]-∞ ; 2]
dist union(intervalle(0, 1, "[]"), intervalle(2, 3, "]]"))   # → [0 ; 1] ∪ ]2 ; 3]
dist intersection(intervalle(0, 5, "[]"), intervalle(3, 8, "][")) # → ]3 ; 5]
dist complementaire(intervalle_reel(0, 1))    # → ]-∞ ; 0[ ∪ ]1 ; +∞[
```

Une inéquation à inconnues n'est ni vraie ni fausse : `si x < 3:` avec `x`
inconnue est une erreur qui invite à utiliser `resoudre`. Une fois les
inconnues remplacées, elle le devient : `(x < 3)(2)` vaut `vrai`.

Les inéquations trigonométriques (une infinité d'intervalles) ne sont pas
résolues : tracer les deux membres aide à lire leurs solutions.

## Matrices et vecteurs

```
quet A <- matrice([[2, 1, 0],
                   [1, 3, 1],
                   [0, 1, 2]])
dist det(A)                       # → 8
dist trace(A)                     # → 7
dist rang(A)                      # → 3
dist valeurs_propres(A)           # → [1, 2, 4]
dist A·A⁻¹ == identite(3)         # → vrai
dist Aᵀ == A                      # → vrai
dist resoudre(A, vecteur(1, 2, 3))    # → (1/2, 0, 3/2)
```

Une matrice s'affiche sur plusieurs lignes :

```
dist inverse(matrice([[1, 2], [3, 4]]))
```

```
⎡  -2    1 ⎤
⎣ 3/2 -1/2 ⎦
```

### Créer

| Fonction | Résultat |
|---|---|
| `matrice([[1, 2], [3, 4]])` | depuis une liste de lignes |
| `matrice(l, c)` | nulle, `l` lignes et `c` colonnes |
| `matrice(l, c, f)` | coefficients `f(i, j)` |
| `vecteur(1, 2, 3)` | vecteur colonne, affiché `(1, 2, 3)` |
| `identite(n)`, `matrice_nulle(l, c)`, `uns(l, c)` | identité, nulle, remplie de 1 |
| `diagonale(1, 2, 3)` | diagonale |
| `matrice_aleatoire(l, c)` | coefficients au hasard |

### Calculer

- `+`, `-`, `*` ou `·` (produit matriciel), `/` par un nombre ou une
  matrice inversible, `**` ou `ⁿ` (puissance entière, `A⁻¹`), `×` (produit
  vectoriel).
- Les coefficients restent exacts : entiers, fractions, racines, et même
  expressions (matrices symboliques).
- `det`, `trace`, `rang`, `inverse`, `transposee`, `comatrice`, `noyau`,
  `image`, `echelonnee`, `polynome_caracteristique`, `valeurs_propres`,
  `vecteurs_propres`, `diagonaliser` (→ `[P, D]`), `est_diagonalisable`,
  `est_inversible`, `est_symetrique`, `exp_matrice`.
- Décompositions (décimales) : `lu`, `qr`, `cholesky`, `svd`.
- Vecteurs : `produit_scalaire(u, v)` ou `u · v`, `u × v`, `norme(u)`,
  `orthonormaliser([u, v, …])`.

```
dist vecteur(1, 0, 0) × vecteur(0, 1, 0)      # → (0, 0, 1)
dist vecteur(1, 2, 3) · vecteur(4, 5, 6)      # → 32
dist norme(vecteur(3, 4))                     # → 5
dist (matrice([[1, 1], [1, 0]]) ** 50)[1, 2]  # → 12586269025
dist noyau(matrice([[1, 2, 3], [4, 5, 6], [7, 8, 9]]))   # → [(1, -2, 1)]
```

```
symboles a, b
quet M <- matrice([[a, b], [b, a]])
dist factoriser(det(M))           # → (a - b)(a + b)
dist valeurs_propres(M)           # → [a - b, a + b]
```

### Indices

Comme en maths, les indices commencent à 1 : `M[i, j]` est le coefficient
de la ligne `i`, colonne `j` ; `M[i]` est la ligne `i` (un vecteur) ;
`M[-1]` la dernière. `M[i, j] <- v` modifie la matrice, partagée par
référence comme une liste. `por cadhuna ligne in M` parcourt les lignes,
`longueur(M)` en donne le nombre ; `en_liste(M)` rend une liste de listes.

```
quet M <- matrice([[1, 2], [3, 4]])
dist M[2, 1]                      # → 3
dist M[1]                         # → (1, 2)
dist longueur(M)                  # → 2
dist somme(vecteur(1, 2, 3))      # → 6
```

## Arithmétique et dénombrement

```
dist est_premier(2 ** 61 - 1)             # → vrai
dist factoriser(360)                      # → 2³·3²·5
dist facteurs_premiers(360)               # → [[2, 3], [3, 2], [5, 1]]
dist diviseurs(28)                        # → [1, 2, 4, 7, 14, 28]
dist premiers(30)                         # → [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]
dist pgcd(84, 120)                        # → 12
dist ppcm(84, 120)                        # → 840
dist bezout(240, 46)                      # → [2, -9, 47]
dist inverse_modulaire(3, 7)              # → 5
dist puissance_modulaire(2, 100, 1000007) # → 698635
dist restes_chinois([2, 3, 2], [3, 5, 7]) # → [23, 105]
dist phi(100)                             # → 40
dist binomial(52, 5)                      # → 2598960
dist arrangements(5, 2)                   # → 20
dist catalan(10)                          # → 16796
dist partitions(100)                      # → 190569292
dist bernoulli(12)                        # → -691/2730
```

`bezout(a, b)` donne `[d, u, v]` avec `a·u + b·v = d` ; `restes_chinois`
donne `[x, m]` : les solutions sont les `x + k·m`.

Aussi : `premier_suivant`, `premier_precedent`, `nieme_premier`,
`nombre_diviseurs`, `somme_diviseurs`, `mobius`, `jacobi`,
`ordre_multiplicatif`, `valuation`, `racine_entiere`, `est_carre_parfait`,
`chiffres`, `stirling`, `bell`.

## Analyse numérique

Ces fonctions prennent une fonction Fari ou une expression.

```
symboles x
savir f(t):
    returnar t * t - 2
ci fine
dist zero(f, 0, 2)                        # → 1.4142135624
dist zeros(savir(t): t ** 3 - t, -2, 2)   # → [-1.0, 0.0, 1.0]
dist integrale_numerique(f, 0, 3)         # → 3.0
dist derivee_numerique(f, 1)              # → 2.0
dist minimiser(x² - 4x, -10, 10)["valeur"]    # → -4.0
dist spline([0, 1, 2], [0, 1, 0], 0.5)    # → 0.6875
dist regression([1, 2, 3, 4], [2, 4, 6, 8], 1)   # → 2.0x
```

- `zero(f, a, b)` (changement de signe) ou `zero(f, x0)` (Newton) ;
  `newton`, `dichotomie`.
- `minimiser(f, a, b)`, `maximiser(f, a, b)` → `{"x": …, "valeur": …}`.
- `edo(f, t0, y0, t1)` résout y' = f(t, y) (y réel ou vecteur) et rend
  `{"t": [...], "y": [...]}`.
- `suite(f, u0, n)` → `[u0, u1, …, un]` avec u(k+1) = f(u(k)).
- `regression(xs, ys, degré)` rend le polynôme des moindres carrés ;
  `regression_lineaire(xs, ys)` rend `{"a", "b", "r2"}`.

## Probabilités et statistiques

Avec une probabilité exacte, les lois discrètes rendent des valeurs
exactes.

```
dist binomiale_proba(3, 10, ½)            # → 15/128
dist binomiale_repartition(3, 10, ½)      # → 11/64
dist hypergeometrique_proba(1, 10, 3, 2)  # → 7/15
dist arrondir(poisson_proba(2, 3), 4)     # → 0.224
dist arrondir(normale_repartition(1.96), 4)   # → 0.975
dist arrondir(normale_quantile(0.975), 4)     # → 1.96
dist arrondir(student_quantile(0.975, 10), 4) # → 2.2281
dist esperance([0, 1], [⅔, ⅓])            # → 1/3
dist moyenne([½, ⅓])                      # → 5/12
```

| Loi | Fonctions |
|---|---|
| binomiale, Poisson, géométrique | `_proba(k, …)`, `_repartition(k, …)` |
| hypergéométrique | `hypergeometrique_proba(k, N, K, n)` |
| normale | `normale_densite(x, μ, σ)`, `normale_repartition(x, μ, σ)`, `normale_quantile(p, μ, σ)`, `normale_proba(a, b, μ, σ)` ; par défaut μ = 0, σ = 1 |
| Student, χ², Fisher | `_densite`, `_repartition` (et `_quantile` pour Student et χ²) |
| exponentielle, uniforme, gamma, bêta | `_densite`, `_repartition` |
| tirages | `alea_normale(μ, σ, n)`, `alea_binomiale`, `alea_poisson`, `alea_geometrique`, `alea_exponentielle`, `alea_uniforme` |

Aussi : `esperance(valeurs, probas)`, `variance_loi(valeurs, probas)`,
`quantile(liste, p)`.

## Courbes

`tracer(f, a, b)` ouvre une fenêtre avec la courbe de `f` entre `a` et `b` ;
`f` est une expression, une fonction Fari, ou une liste des deux.

```
symboles x
tracer([sin(x), cos(x)], -2π, 2π)
```

Pour une figure à plusieurs éléments, `figure(options)` en commence une,
les fonctions ci-dessous y ajoutent, puis `afficher_figure()` l'ouvre et
`enregistrer_figure("courbe.png")` (ou `.svg`) l'écrit.

| Fonction | Trace |
|---|---|
| `courbe(f, a, b, options)` | courbe de f (ou d'une liste de fonctions) |
| `courbe_parametrique(fx, fy, t0, t1)` | courbe (x(t), y(t)) |
| `courbe_polaire(r, t0, t1)` | courbe r(θ) (par défaut sur [0 ; 2π]) |
| `courbe_implicite(f, x0, x1, y0, y1)` | courbe f(x, y) = 0 |
| `nuage(xs, ys)` | nuage de points |
| `histogramme(données, classes)` | histogramme (`{"densite": vrai}` : aire 1) |
| `segment(x0, y0, x1, y1)`, `placer_point(x, y, nom)`, `texte_figure(x, y, texte)` | annotations |

```
symboles x, y, t
figure({"titre": "Cœur et cercle", "orthonorme": vrai})
courbe_parametrique(16sin(t)³, 13cos(t) - 5cos(2t) - 2cos(3t) - cos(4t), 0, 2π, {"nom": "cœur"})
courbe_implicite(x² + y² - 225, -20, 20, -20, 20)
enregistrer_figure("coeur.png")
```

Options de la figure (`figure` ou `tracer`) : `"titre"`, `"xmin"`, `"xmax"`,
`"ymin"`, `"ymax"`, `"largeur"`, `"hauteur"` (800 × 560 par défaut),
`"grille"`, `"axes"`, `"orthonorme"`, `"legende"`, `"etiquette_x"`,
`"etiquette_y"`, `"graduations_pi"` (automatique quand les bornes sont des
multiples de π), et pour `tracer`, `"fichier"` pour écrire au lieu
d'afficher. Options d'un tracé : `"nom"` (dans la légende), `"couleur"`,
`"epaisseur"`, `"pointilles"`.

Les couleurs suivent une palette lisible aussi par les daltoniens ; une
légende apparaît dès deux séries nommées. Les asymptotes coupent la courbe
au lieu de la relier.

Dans la fenêtre :

| Geste | Effet |
|---|---|
| molette | zoom autour du curseur |
| glisser | déplacer la vue |
| `+`, `-` | zoom au centre |
| `R` ou `Origine` | revenir à la vue de départ |
| `O` | repère orthonormé |
| `S` | enregistrer la vue dans `figure.png` (puis `figure_2.png`…) |
| `Échap` ou `Q` | fermer |

Le programme reprend quand la fenêtre est fermée. Sans écran,
`afficher_figure` donne une erreur qui propose `enregistrer_figure`.

## Bon à savoir

- **Rien ne change pour les programmes existants** : `7 / 2` vaut `3.5`,
  `sin(0)` vaut `0.0`, `puissance(2, 10)` vaut `1024.0`, et les fonctions
  d'avant sur des listes de listes (`determinant`, `inverse_matrice`,
  `matrice_transposee`, `produit_scalaire`…) rendent les mêmes réels. Les
  nouvelles (`det`, `inverse`, `transposee`…) calculent exactement.
- Ce qui change : `matrice(…)` crée une vraie matrice (indices à partir de
  1) ; `fraction(n, d)` rend une vraie fraction (`f["num"]` et `f["den"]`
  marchent toujours) ; `sqrt(-4)` vaut `2i` au lieu de NaN ; un réel infini
  s'affiche `∞` ; `2x` est un produit au lieu d'une erreur de nombre ; `|`
  sert de valeur absolue (dans `fari --shell`, `cmd | autre` reste un
  tuyau).
- Un nombre décimal « contamine » un calcul exact : `√2 + 1.0` est décimal.
  `exact(0.1)` donne `1/10`.
- `x` reste une variable ordinaire tant qu'on ne l'a pas déclarée
  inconnue : `quet x <- 3` puis `2x` vaut `6`.
- Les expressions se comparent exactement : `(x + 1)² == x² + 2x + 1` est
  une équation, vraie dans un `si` car ses membres sont égaux une fois
  développés.
