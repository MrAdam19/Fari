# Physique en Fari

Fari calcule la physique **avec les unités** (voir [SCIENCE.md](SCIENCE.md)) :
chaque fonction vérifie la nature de ce qu'on lui donne et rend une
grandeur. Il y a des fonctions pour la mécanique, les fluides,
l'électricité (avec un **solveur de circuits**, comme SPICE), l'optique,
les ondes et le son, la thermique, la relativité et la physique atomique,
ainsi qu'une table de matériaux. Et des **simulations** : des corps soumis
à la pesanteur, à la gravitation, à des ressorts, des tiges, des champs
électriques et magnétiques ou à vos propres forces, qu'on fait avancer et
qu'on regarde bouger dans une fenêtre.

Les programmes de [`exemples/physique/`](exemples/physique/) montrent tout
cela en action.

- [Premier aperçu](#premier-aperçu)
- [Mécanique](#mécanique)
- [Gravitation et orbites](#gravitation-et-orbites)
- [Fluides](#fluides)
- [Électricité](#électricité)
- [Circuits](#circuits)
- [Optique](#optique)
- [Ondes et son](#ondes-et-son)
- [Thermique](#thermique)
- [Relativité](#relativité)
- [Physique atomique](#physique-atomique)
- [Matériaux](#matériaux)
- [Simulations](#simulations)
- [Animer une simulation](#animer-une-simulation)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
dist poids(70 kg)                                # → 686.4655 N
dist projectile(20 m/s, 45°)["portee"]           # → 40.7886485191 m
dist periode_pendule(1 m)                        # → 2.00640929259 s
dist loi_ohm(12 V, 4 Ω)                          # → 3 A
dist lentille(10 cm, -30 cm)["position_image"]   # → 15 cm
dist chaleur(1 kg, "eau", 20 °C, 100 °C)         # → 334.48 kJ

quet s <- simulation({"gravite": 9.81 m/s²})
quet balle <- s.corps({"masse": 0.5 kg, "vitesse": [10 m/s, 10 m/s]})
s.avancer(1 s)
dist balle.position                              # → [10 m, 5.095 m]
```

## Mécanique

La pesanteur vaut `g` = 9,806 65 m/s² (valeur conventionnelle) ; l'option
`{"g": …}` la change.

```
dist poids(70 kg, {"g": 1.62 m/s²})              # → 113.4 N
dist energie_cinetique(1200 kg, 90 km/h)         # → 375000 J
dist energie_potentielle(2 kg, 10 m)             # → 196.133 J
dist energie_elastique(200 N/m, 5 cm)            # → 0.25 J
dist quantite_mouvement(0.16 kg, 30 m/s)         # → 4.8 kg·m/s
dist travail(50 N, 10 m, 60°)                    # → 250 J
dist force_centripete(1000 kg, 20 m/s, 50 m)     # → 8000 N
```

**Chute et tir** (sans frottement) :

```
dist chute_libre(20 m)                           # → {duree: 2.0196199771 s, vitesse: 19.8057062485 m/s}
quet p <- projectile(20 m/s, 45°)
dist p["portee"]                                 # → 40.7886485191 m
dist p["hauteur_max"]                            # → 10.1971621298 m
dist p["duree"]                                  # → 2.88419299633 s
dist projectile(10 m/s, 30°, {"hauteur": 2 m})["portee"]   # → 11.492797741 m
```

**Oscillateurs** : la période d'un pendule simple est exacte pour une
amplitude donnée (intégrale elliptique), et vaut 2π√(L/g) pour les petites
oscillations.

```
dist periode_pendule(1 m)                        # → 2.00640929259 s
dist periode_pendule(1 m, {"amplitude": 60°})    # → 2.15324235178 s
dist periode_ressort(0.5 kg, 20 N/m)             # → 0.99345882658 s
```

**Chocs frontaux** : vitesses après le choc (`"rebond"` : 1 élastique,
0 mou) :

```
dist choc(1 kg, 2 m/s, 3 kg, 0 m/s)              # → [-1 m/s, 1 m/s]
dist choc(1 kg, 2 m/s, 1 kg, 0 m/s, {"rebond": 0})   # → [1 m/s, 1 m/s]
```

## Gravitation et orbites

```
dist force_gravitation(constante("M⊕"), 70 kg, constante("R⊕"))   # → 687.415635095 N
dist champ_gravitation(constante("M⊕"), constante("R⊕"))          # → 9.8202233585 m/s²
dist vitesse_orbitale(constante("M⊕"), 6771 km)                  # → 7672.59864839 m/s
dist periode_orbitale(constante("M⊕"), 6771 km)                  # → 92.4142515997 min
dist periode_orbitale(constante("M☉"), 1 ua)                     # → 365.256898328 j
dist vitesse_liberation(constante("M⊕"), constante("R⊕"))        # → 11186.1279659 m/s
```

## Fluides

Le fluide est l'eau par défaut ; `{"fluide": …}` prend un nom de la
[table des matériaux](#matériaux) ou une masse volumique.

```
dist pression_hydrostatique(10 m)                # → 97.870367 kPa
dist pression_hydrostatique(10 m, {"p0": 1 atm}) # → 1.99195367 bar
dist poussee_archimede(1 L)                      # → 9.7870367 N
dist poussee_archimede(1 m³, {"fluide": "air"})  # → 11.8072066 N
dist reynolds(1000 kg/m³, 1 m/s, 2 cm, 1 mPa·s)  # → 20000
```

## Électricité

`loi_ohm` et `puissance_electrique` reçoivent deux grandeurs et trouvent
la troisième d'après leurs unités :

```
dist loi_ohm(12 V, 4 Ω)                          # → 3 A
dist loi_ohm(5 V, 20 mA)                         # → 250 Ω
dist loi_ohm(470 Ω, 10 mA)                       # → 4.7 V
dist puissance_electrique(230 V, 10 A)           # → 2300 W
dist puissance_electrique(12 V, 6 Ω)             # → 24 W
```

**Associations** : `serie` et `parallele` reconnaissent les résistances,
bobines et condensateurs.

```
dist serie(100 Ω, 220 Ω, 330 Ω)                  # → 650 Ω
dist parallele(100 Ω, 100 Ω)                     # → 50 Ω
dist parallele([1 kΩ, 2 kΩ])                     # → 0.666666666667 kΩ
dist serie(1 µF, 1 µF)                           # → 0.5 µF
dist parallele(1 µF, 2.2 µF)                     # → 3.2 µF
dist resistance_fil("cuivre", 10 m, 1.5 mm²)     # → 0.112 Ω
dist resistance_fil("cuivre", 10 m, 1.5 mm², {"temperature": 80 °C})   # → 0.1391488 Ω
```

**Circuits RC, RL, RLC** :

```
quet rc <- circuit_rc(10 kΩ, 100 µF, {"tension": 5 V, "temps": 1 s})
dist rc["constante_temps"]                       # → 1 s
dist rc["tension_condensateur"]                  # → 3.16060279414 V
dist circuit_rl(10 Ω, 50 mH)["constante_temps"]  # → 0.005 s
quet rlc <- circuit_rlc(10 Ω, 10 mH, 1 µF)
dist rlc["frequence_propre"]                     # → 1591.54943092 Hz
dist rlc["facteur_qualite"]                      # → 10
dist rlc["regime"]                               # → pseudo-périodique
```

**Électrostatique** :

```
dist force_coulomb(1 µC, 2 µC, 10 cm)            # → 1.79751035724 N
dist champ_electrique(1 nC, 1 cm)                # → 89875.517862 V/m
dist energie_condensateur(100 µF, 12 V)          # → 0.0072 J
dist energie_bobine(50 mH, 2 A)                  # → 0.1 J
```

## Circuits

`circuit` résout un circuit linéaire par l'**analyse nodale modifiée**
(la méthode de SPICE). Chaque composant s'écrit `[nom, nœud, nœud,
valeur]`, ou en texte `R1 a b 1 kΩ` (les composants séparés par `;` ou
des retours à la ligne `\n`). La première lettre du nom
donne sa sorte : `R` résistance, `C` condensateur, `L` bobine, `V` (ou
`E`, `U`) source de tension (borne + puis borne −), `I` source de courant
(le courant la traverse du premier nœud vers le second). La masse
s'appelle `0` (ou `masse`).

```
quet c <- circuit("V1 a 0 12 V; R1 a b 1 kΩ; R2 b 0 2 kΩ")
dist c["potentiels"]                             # → {a: 12 V, b: 8 V}
dist c["courants"]["R1"]                         # → 0.004 A
dist c["puissances"]                             # → {V1: -0.048 W, R1: 0.016 W, R2: 0.032 W}
```

Le résultat donne les `potentiels` des nœuds, et pour chaque composant sa
`tension` (premier nœud moins second), son `courant` (du premier nœud vers
le second ; pour une source de tension, le courant qu'elle débite) et la
`puissance` qu'il reçoit (négative pour une source qui fournit).

```
quet pont <- circuit([
    ["V1", "a", "0", 10 V],
    ["R1", "a", "b", 1 kΩ], ["R2", "b", "0", 1 kΩ],
    ["R3", "a", "c", 2 kΩ], ["R4", "c", "0", 1 kΩ],
    ["R5", "b", "c", 500 Ω]])
dist pont["potentiels"]                          # → {a: 10 V, b: 4.5 V, c: 4 V}
dist pont["courants"]["R5"]                      # → 0.001 A
```

En **régime sinusoïdal**, l'option `"frequence"` remplace condensateurs et
bobines par leurs impédances complexes ; chaque tension et courant est
alors `{"valeur": …, "phase": …}` (valeurs efficaces). Un filtre RC à sa
fréquence de coupure :

```
quet f <- circuit([["V1", "e", "0", 1 V], ["R1", "e", "s", 1 kΩ], ["C1", "s", "0", 1 µF]],
    {"frequence": 1 / (2 * π * 1 kΩ * 1 µF)})
dist f["potentiels"]["s"]                        # → {valeur: 0.707106781187 V, phase: -45°}
```

## Optique

**Lentilles minces** : distances algébriques sur l'axe, la lumière allant
dans le sens positif (un objet réel est donc à `OA < 0`).

```
quet img <- lentille(10 cm, -30 cm)
dist img["position_image"]                       # → 15 cm
dist img["grandissement"]                        # → -0.5
dist [img["image"], img["sens"]]                 # → ["réelle", "renversée"]
dist lentille(10 cm, -5 cm)["image"]             # → virtuelle
dist vergence(25 cm)                             # → 4 δ
```

**Réfraction** : les indices se donnent en nombres ou par le nom du milieu.

```
dist refraction("air", 30°, "eau")               # → 22.0369018089°
dist refraction(1, 45°, 1.5)                     # → 28.1255057021°
dist angle_limite("verre", "air")                # → 41.1541772658°
dist indice_refraction("diamant")                # → 2.417
dist refraction("verre", 60°, "air")             # → ✦ réflexion totale
```

**Ondes lumineuses** : longueur d'onde, fréquence ou énergie, au choix.

```
dist energie_photon(500 nm)                      # → 2.479683969 eV
dist couleur_lumiere(589 nm)                     # → {nom: "jaune", rvb: "#ffe200"}
dist couleur_lumiere(450 nm)["nom"]              # → bleu
dist interfrange(633 nm, 2 m, 0.5 mm)            # → 2.532 mm
dist diffraction(633 nm, 0.1 mm) en °            # → 0.362682284318°
dist reseau(589 nm, 1 µm, 1)                     # → 36.0860772378°
quet pe <- effet_photoelectrique(400 nm, "Na")
dist pe["energie_cinetique"]                     # → 0.7396049608 eV
dist pe["seuil"]                                 # → 525.35677 nm
```

## Ondes et son

```
dist vitesse_son(20 °C)                          # → 343.2146227 m/s
dist vitesse_son("acier")                        # → 5596 m/s
dist doppler(440 Hz, {"source": 30 m/s})         # → 482.172523962 Hz
dist doppler(440 Hz, {"source": -30 m/s})        # → 404.611260054 Hz
dist niveau_sonore(1e-6 W/m²)                    # → 60 dB
dist intensite_sonore(80 dB)                     # → 0.0001 W/m²
dist somme_niveaux(60 dB, 60 dB)                 # → 63.0102999566 dB
dist frequences_corde(65 cm, {"tension": 70 N, "masse_lineique": 0.5 g/m, "n": 3})   # → [287.819798983 Hz, 575.639597965 Hz, 863.459396948 Hz]
dist battements(440 Hz, 444 Hz)                  # → 4 Hz
```

Pour `doppler`, une vitesse est positive quand la source et l'observateur
se rapprochent.

## Thermique

`chaleur(m, c, ΔT)` ou `chaleur(m, matériau, T1, T2)` :

```
dist chaleur(1 kg, "eau", 20 °C, 100 °C)         # → 334.48 kJ
dist chaleur(500 g, 897 J/(kg·K), 30 K)          # → 13.455 kJ
dist chaleur_latente("eau", "vaporisation")      # → 2256 kJ/kg
dist changement_etat(1 kg, "glace", "fusion")    # → 334 kJ
dist changement_etat(200 g, "eau", "condensation")   # → -451.2 kJ
dist equilibre_thermique([[1 kg, "eau", 80 °C], [2 kg, "eau", 20 °C]])   # → 40 °C
dist equilibre_thermique([[200 g, "cuivre", 100 °C], [500 g, "eau", 20 °C]])   # → 22.8419838524 °C
dist rendement_carnot(500 K, 300 K)              # → 40 %
dist flux_thermique("verre", 1 m², 20 K, 4 mm)   # → 5000 W
dist rayonnement(5778 K)                         # → 63200699.7348 W/m²
dist rayonnement(310 K, {"surface": 1.8 m², "emissivite": 0.98})   # → 923.755618212 W
dist loi_wien(5778 K)                            # → 501.5181646 nm
```

## Relativité

Une vitesse se donne en m/s ou en fraction de c :

```
dist facteur_lorentz(0.8)                        # → 1.66666666667
dist facteur_lorentz(0.99 * constante("c"))      # → 7.08881205008
dist dilatation_temps(2.2 µs, 0.99)              # → 15.5953865102 µs
dist contraction_longueur(100 m, 0.6)            # → 80 m
dist energie_masse(1 g)                          # → 8.98755178737×10¹³ J
dist energie_relativiste(constante("me"), 0.9)["energie_cinetique"] en MeV   # → 0.661313042111 MeV
dist addition_vitesses(0.5, 0.5)                 # → 0.8
```

## Physique atomique

```
dist de_broglie(constante("me"), 1e6 m/s)        # → (727.38950934 ± 0.00000022) pm
dist niveau_hydrogene(1)                         # → -13.59828726 eV
dist niveau_hydrogene(2)                         # → -3.399571816 eV
dist raie_hydrogene(3, 2)                        # → 656.46961 nm
dist serie_hydrogene("Balmer", 4)                # → [656.46961 nm, 486.27378 nm, 434.17302 nm, 410.2935 nm]
dist serie_hydrogene("Lyman", 1)                 # → [121.56845 nm]
```

Les longueurs d'onde de l'hydrogène sont dans le vide, avec la constante
de Rydberg corrigée de la masse du noyau.

## Matériaux

Une table de matériaux courants donne masses volumiques, capacités
thermiques massiques, conductivités thermiques, résistivités (et leur
coefficient de température), indices de réfraction, vitesses du son,
températures et chaleurs latentes de changement d'état :

```
dist masse_volumique("acier")                    # → 7850 kg/m³
dist capacite_thermique_massique("aluminium")    # → 897 J/(kg·K)
dist conductivite_thermique("cuivre")            # → 401 W/(m·K)
dist resistivite("argent")                       # → 1.59×10⁻⁸ Ω·m
dist masse_volumique(500 g, 200 cm³)             # → 2500 kg/m³
dist materiau("eau")["chaleur_latente_vaporisation"]   # → 2256 kJ/kg
dist longueur(materiaux()) > 50                  # → vrai
dist masse_volumique("adamantium")               # → ✦ matériau « adamantium » inconnu
```

`materiau(nom)` rend toutes les propriétés connues ; `materiaux()` la liste
des noms.

## Simulations

`simulation({options})` crée un monde vide ; on y place des **corps**
(points matériels, éventuellement sphériques), des **ressorts**, des
**liens** rigides (tiges sans masse), un **sol** ou une **boîte**, puis on
le fait **avancer** :

```
quet s <- simulation({"gravite": 9.81 m/s²})
quet balle <- s.corps({"masse": 0.5 kg, "position": [0 m, 0 m], "vitesse": [10 m/s, 10 m/s]})
s.avancer(1 s)
dist balle.position                              # → [10 m, 5.095 m]
dist balle.vitesse                               # → [10 m/s, 0.19 m/s]
dist s.temps                                     # → 1 s
```

Options de `simulation` : `"dimensions"` (2 ou 3), `"gravite"` (une
accélération, ou `vrai` pour g), `"gravitation"` (attraction mutuelle des
corps), `"electrique"` (forces de Coulomb entre charges),
`"champ_electrique"`, `"champ_magnetique"` (un nombre : champ
perpendiculaire au plan), `"collisions"` (chocs entre corps, `vrai` par
défaut), `"rebond"` (coefficient de restitution des chocs), `"pas_max"`,
`"tolerance"` (erreur relative visée, 10⁻⁹ par défaut).

Options d'un corps : `"masse"` (obligatoire), `"position"`, `"vitesse"`,
`"rayon"`, `"charge"`, `"nom"`, `"couleur"`, `"fixe"`, `"frottement"`
(coefficient de frottement fluide linéaire, N·s/m) et
`"frottement_quadratique"` (N·s²/m²).

**Avancer jusqu'à un événement** : `"arret"` reçoit une fonction de l'état
des corps (une liste de dictionnaires `"position"`, `"vitesse"`, `"masse"`…)
et du temps ; la simulation s'arrête dès qu'elle rend vrai. `avancer` rend
la durée simulée :

```
quet s <- simulation({"gravite": 9.81 m/s²})
quet balle <- s.corps({"masse": 0.5 kg, "vitesse": [14.142 m/s, 14.142 m/s]})
quet d <- s.avancer(10 s, {"arret": savir(c, t): t > 0.1 s et c[1]["position"][2] <= 0 m})
dist d.chiffres(4)                               # → 2.883 s
dist balle.x.chiffres(4)                         # → 40.77 m
```

**Pendule** (lien rigide accroché à un point fixe) : la tension est
calculée à chaque instant, et l'énergie est conservée.

```
quet s <- simulation({"gravite": vrai})
quet m <- s.corps({"masse": 1 kg, "position": [1 m, 0 m]})
s.lien([0 m, 0 m], m)
s.avancer(2 s)
dist arrondir(s.energie()["totale"], 6)          # → 0 J
```

**Ressort amorti** :

```
quet s <- simulation()
quet c <- s.corps({"masse": 1 kg, "position": [1.2 m, 0 m]})
s.ressort([0 m, 0 m], c, {"raideur": 100 N/m, "longueur": 1 m, "amortissement": 2 N·s/m})
s.avancer(10 s)
dist c.x.chiffres(3)                             # → 1.00 m
```

**Orbite** : la gravitation mutuelle entre corps.

```
quet o <- simulation({"gravitation": vrai})
quet terre <- o.corps({"masse": constante("M⊕"), "fixe": vrai})
quet sat <- o.corps({"masse": 1000 kg, "position": [7000 km, 0 m], "vitesse": [0 m/s, vitesse_orbitale(constante("M⊕"), 7000 km)]})
o.avancer(periode_orbitale(constante("M⊕"), 7000 km))
dist (sat.x en km).chiffres(6)                   # → 7000.00 km
```

**Particule chargée** dans un champ magnétique (force de Lorentz) :

```
quet q <- simulation({"champ_magnetique": 1 T})
quet p <- q.corps({"masse": constante("mp"), "charge": constante("e"), "vitesse": [1e6 m/s, 0 m/s]})
q.avancer(32.8 ns)
dist (p.y en mm).chiffres(3)                     # → -20.9 mm
```

**Forces écrites en Fari** : `s.force(f)` ajoute une force `f(etat, t)` sur
chaque corps (`etat` est un dictionnaire comme ci-dessus ; rendre `nul`
pour aucun effet) :

```
quet s <- simulation()
quet c <- s.corps({"masse": 2 kg})
s.force(savir(e, t): [4 N, 0 N])
s.avancer(1 s)
dist c.vitesse                                   # → [2 m/s, 0 m/s]
```

Ce qu'on peut lire : `s.temps`, `s.corps` (la liste), `s.energie()`
(cinétique, pesanteur, élastique, gravitation, électrique et totale),
`s.quantite_mouvement` ; pour un corps : `position`, `vitesse`,
`acceleration`, `x`, `y`, `z`, `vx`, `vy`, `vz`, `masse`, `charge`, `nom`,
`energie_cinetique`, `quantite_mouvement` et `trajectoire`
(`{"t": […], "x": […], "y": […], "vx": …}` en unités SI, à tracer avec
`nuage`) :

```text
quet tr <- balle.trajectoire
figure({"titre": "Trajectoire"})
nuage(tr["x"], tr["y"], {"relier": vrai})
afficher_figure()
```

L'intégration se fait par la méthode de Runge-Kutta de Dormand-Prince
(ordre 5), à pas adaptatif pour une erreur relative de 10⁻⁹ ; les chocs
limitent le pas pour qu'aucun corps ne traverse un autre ou le sol.

## Animer une simulation

`s.animer({options})` ouvre une fenêtre et montre la simulation en temps
réel : corps, ressorts en zigzag, tiges, sol, boîte, traces, temps et
énergie. **Espace** met en pause, **Échap** termine.

```text
quet s <- simulation({"gravite": vrai})
quet a <- s.corps({"masse": 1 kg, "position": [1 m, 0 m], "rayon": 6 cm})
quet b <- s.corps({"masse": 1 kg, "position": [2 m, 0 m], "rayon": 6 cm})
s.lien([0 m, 0 m], a)
s.lien(a, b)
s.animer({"duree": 30 s})
```

Options : `"duree"` (sinon jusqu'à la fermeture), `"vitesse"` (2 : deux
fois plus vite que le temps réel ; pour une orbite, 86400 montre un jour
par seconde), `"echelle"` (pixels par mètre, sinon choisie d'après la
place des corps), `"centre"`, `"traces"` (`faux` pour les cacher),
`"largeur"`, `"hauteur"`, `"titre"`, `"plan"` (`"xz"` ou `"yz"` en 3D).
L'animation utilise le moteur des jeux : elle marche aussi sans écran pour
les tests (voir [JEUX.md](JEUX.md), « Tester sans écran »).

## Bon à savoir

- Dans le code, `45°` vaut π/4 : un angle sans unité est en radians.
- Les vecteurs s'écrivent en listes de grandeurs (`[3 m, 4 m]`) ; un
  nombre seul y est en unités SI.
- `collision` reste la fonction des jeux (contact entre deux formes) ; un
  choc entre deux masses s'écrit `choc`. `avancer`, `corps`, `sol`,
  `force`, `lien`, `ressort`, `animer` ne concernent une simulation que si
  on les appelle sur elle (`s.avancer(…)`) ; `avancer()` seul reste la page
  suivante du navigateur.
- Dans une force ou une condition d'arrêt, la simulation est en train
  d'avancer : on lit l'état reçu en argument, pas `s` ni ses corps.
- Les valeurs des matériaux sont des valeurs usuelles vers 20–25 °C
  (sources : pages de Wikipédia en anglais tirées du CRC Handbook ;
  masses volumiques des métaux : PubChem). Le niveau sonore en décibels est
  une étiquette : `somme_niveaux` additionne les intensités.
