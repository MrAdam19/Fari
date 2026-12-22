# Chimie en Fari

Fari connaît les **118 éléments** et **3 558 noyaux atomiques**. Il lit
les formules chimiques (`H2SO4`, `Ca(OH)2`, `CuSO4·5H2O`, `SO4^2-`) et les
noms des espèces (« sulfate de fer(III) », « eau », « éthanol »). Il
**équilibre les équations**, dresse les tableaux d'avancement et calcule
les grandeurs de réaction (enthalpie, entropie, enthalpie libre, constante
d'équilibre). Il donne le **pH de n'importe quel mélange**, trace les
courbes de titrage, et traite l'oxydoréduction : demi-équations, piles,
formule de Nernst. Il sait aussi la radioactivité (demi-vies,
désintégrations, datation) et la cinétique.

Tout s'appuie sur les grandeurs de la science de Fari (voir
[SCIENCE.md](SCIENCE.md)). Les masses, les concentrations et les volumes
portent leur unité, et les résultats aussi : `masse_molaire("H2O")` vaut
`18.015 g/mol`, pas `18.015`.

Les programmes de [`exemples/chimie/`](exemples/chimie/) montrent tout cela
en action.

- [Premier aperçu](#premier-aperçu)
- [Éléments](#éléments)
- [Espèces chimiques](#espèces-chimiques)
- [Noms des espèces](#noms-des-espèces)
- [Masse molaire et composition](#masse-molaire-et-composition)
- [Quantités de matière et solutions](#quantités-de-matière-et-solutions)
- [Gaz parfaits](#gaz-parfaits)
- [Équations de réaction](#équations-de-réaction)
- [Avancement](#avancement)
- [Thermochimie](#thermochimie)
- [Équilibres](#équilibres)
- [Acides et bases](#acides-et-bases)
- [Titrages](#titrages)
- [Solubilité](#solubilité)
- [Oxydoréduction](#oxydoréduction)
- [Cinétique](#cinétique)
- [Noyaux et radioactivité](#noyaux-et-radioactivité)
- [Chimie organique : SMILES](#chimie-organique--smiles)
- [Données et sources](#données-et-sources)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
dist equilibrer("C3H8 + O2 -> CO2 + H2O")       # → C₃H₈ + 5 O₂ → 3 CO₂ + 4 H₂O
dist masse_molaire("C6H12O6")                    # → 180.156 g/mol
dist quantite(9 g, "glucose").chiffres(3)        # → 0.0500 mol
dist ph(0.1 M, "CH3COOH")                        # → 2.88
dist enthalpie_reaction("CH4 + 2 O2 -> CO2 + 2 H2O")   # → -890.3 kJ/mol
dist nom("Fe2(SO4)3")                            # → sulfate de fer(III)
dist demi_vie("C-14")                            # → 5700 a
```

## Éléments

`element` accepte le symbole, le nom (français ou anglais) ou le numéro
atomique. Ses attributs donnent toutes ses propriétés :

```
quet fer <- element("Fe")
dist fer                                         # → Fe (fer, Z = 26)
dist element("oxygène").z                        # → 8
dist element(79).nom                             # → or
dist fer.masse_molaire                           # → 55.845 g/mol
dist fer.configuration                           # → [Ar] 4s² 3d⁶
dist [fer.groupe, fer.periode, fer.bloc]         # → [8, 4, "d"]
dist fer.famille                                 # → métal de transition
dist fer.electronegativite                       # → 1.83
dist fer.energie_ionisation                      # → 7.902 eV
dist fer.fusion en °C                            # → 1537.85 °C
dist fer.nombres_oxydation                       # → [3, 2]
dist fer.isotopes                                # → [⁵⁴Fe, ⁵⁶Fe, ⁵⁷Fe, ⁵⁸Fe]
```

Les attributs : `symbole`, `nom`, `nom_anglais`, `z`, `masse_molaire`,
`groupe`, `periode`, `bloc`, `famille`, `configuration`,
`configuration_complete`, `electrons_valence`, `electronegativite`
(Pauling), `rayon` (rayon de van der Waals), `energie_ionisation`,
`affinite_electronique`, `nombres_oxydation`, `etat` (à 25 °C), `fusion`,
`ebullition`, `masse_volumique`, `decouverte` (0 : connu depuis
l'Antiquité), `couleur` (couleur CPK des modèles moléculaires),
`isotopes` (isotopes naturels), `metal`, `radioactif`.

La **configuration électronique** suit la règle de Klechkowski et ses
exceptions (chrome, cuivre, palladium…), y compris pour les ions :

```
dist configuration_electronique("Cu")            # → [Ar] 4s¹ 3d¹⁰
dist configuration_electronique("Fe3+")          # → [Ar] 3d⁵
dist configuration_electronique("Cl-")           # → [Ar]
dist configuration_electronique("Na", {"complete": vrai})   # → 1s² 2s² 2p⁶ 3s¹
```

`elements()` donne la liste des 118 éléments ; avec des critères, une
partie seulement :

```
dist elements({"famille": "halogène"})           # → [F (fluor, Z = 9), Cl (chlore, Z = 17), Br (brome, Z = 35), I (iode, Z = 53), At (astate, Z = 85), Ts (tennesse, Z = 117)]
dist longueur(elements({"periode": 2}))          # → 8
dist elements({"groupe": 18})                    # → [He (hélium, Z = 2), Ne (néon, Z = 10), Ar (argon, Z = 18), Kr (krypton, Z = 36), Xe (xénon, Z = 54), Rn (radon, Z = 86), Og (oganesson, Z = 118)]
```

`tableau_periodique()` dessine le tableau en texte, et `fiche(…)` résume
tout ce que Fari sait d'un élément (`dist fiche("Fe")`).

## Espèces chimiques

Une **espèce** s'écrit par sa formule. Les indices se tapent en chiffres
ordinaires, les charges à la fin, et l'état entre parenthèses :

```
dist espece("H2SO4")                             # → H₂SO₄
dist espece("Ca(OH)2")                           # → Ca(OH)₂
dist espece("CuSO4.5H2O")                        # → CuSO₄·5H₂O
dist espece("SO4^2-")                            # → SO₄²⁻
dist espece("Fe3+")                              # → Fe³⁺
dist espece("NH4+")                              # → NH₄⁺
dist espece("[Fe(CN)6]4-")                       # → [Fe(CN)₆]⁴⁻
dist espece("H2O(l)")                            # → H₂O(l)
dist espece("D2O")                               # → D₂O
```

Pour les charges, sans `^` : avec un seul élément, le chiffre est la
charge (`Fe3+`, `S2-`) ; avec plusieurs, un chiffre seul est un indice et
la charge vaut 1 (`NH4+`, `NO3-`) ; avec deux chiffres, le dernier est la
charge (`SO42-`, `PO43-`). `SO4^2-`, `SO4 2-`, `SO4-2` et `SO₄²⁻` lèvent
toute ambiguïté.

Une espèce se donne aussi par son **nom**, et toutes les fonctions de ce
chapitre acceptent indifféremment une formule, un nom ou une espèce :

```
dist espece("eau")                               # → H₂O
dist espece("sulfate de fer(III)")               # → Fe₂(SO₄)₃
dist espece("chlorure de cobalt(II) hexahydraté")   # → CoCl₂·6H₂O
dist espece("dioxyde de soufre")                 # → SO₂
dist espece("ion permanganate")                  # → MnO₄⁻
```

Les attributs d'une espèce : `formule`, `brute` (formule brute, notation
de Hill), `empirique`, `nom`, `masse_molaire`, `charge`, `etat`,
`composition`, `atomes`, `electrons`.

```
quet acide <- espece("CH3COOH")
dist acide.brute                                 # → C₂H₄O₂
dist acide.composition                           # → {C: 2, H: 4, O: 2}
dist acide.atomes                                # → 8
dist espece("C6H12O6").empirique                 # → CH₂O
dist espece("SO4^2-").electrons                  # → 50
```

## Noms des espèces

`nom` donne le nom d'une espèce : d'abord la table des corps courants,
puis la nomenclature (composés ioniques, composés binaires, alcanes) :

```
dist nom("NaCl")                                 # → chlorure de sodium
dist nom("Fe2(SO4)3")                            # → sulfate de fer(III)
dist nom("NH4NO3")                               # → nitrate d'ammonium
dist nom("CuSO4·5H2O")                           # → sulfate de cuivre(II) pentahydraté
dist nom("N2O4")                                 # → tétraoxyde de diazote
dist nom("PCl5")                                 # → pentachlorure de phosphore
dist nom("Cr2O7^2-")                             # → ion dichromate
dist nom("C8H18")                                # → octane
dist nom("CH3COOH")                              # → acide éthanoïque
```

## Masse molaire et composition

```
dist masse_molaire("H2O")                        # → 18.015 g/mol
dist masse_molaire("CuSO4·5H2O")                 # → 249.677 g/mol
dist masse_molaire("sulfate de fer(III)")        # → 399.858 g/mol
dist masse_molaire("H2O", {"incertitude": vrai}) # → (18.0150 ± 0.0011) g/mol
dist composition_massique("H2O")                 # → {H: 11.19 %, O: 88.81 %}
dist formule_brute("CH3CH2OH")                   # → C₂H₆O
dist formule_empirique({"C": 40 %, "H": 6.71 %, "O": 53.29 %})   # → CH₂O
```

Les masses atomiques sont celles de l'IUPAC (CIAAW, valeurs abrégées). Par
défaut, elles sont données sans incertitude. Avec `{"incertitude": vrai}`,
l'incertitude de chaque élément est propagée.

## Quantités de matière et solutions

`quantite` reconnaît ce qu'on lui donne d'après les unités :

```
dist quantite(36.03 g, "eau")                    # → 2 mol
dist quantite(0.1 M, 250 mL)                     # → 0.025 mol
dist quantite(6.02214076e23)                     # → 1 mol
dist masse(0.5 mol, "NaCl")                      # → 29.22 g
dist nombre_entites(1 mmol)                      # → 6.02214076×10²⁰
```

`M` est le symbole de la mole par litre (`0.1 M` = `0.1 mol/L`), et
s'écrit aussi `mM`, `µM`…

```
dist concentration(0.02 mol, 200 mL)             # → 0.1 mol/L
dist concentration(5.85 g, 1 L, "NaCl")          # → 0.100102669405 mol/L
dist concentration(5 g, 250 mL)                  # → 20 g/L
dist concentration_massique(0.1 M, "NaCl")       # → 5.844 g/L
```

**Préparer une solution** : la masse à peser, ou le volume à prélever pour
un liquide.

```
dist preparer(0.1 M, 250 mL, "CuSO4·5H2O")       # → 6.241925 g
dist preparer(0.5 M, 100 mL, "H2SO4", {"pureté": 98 %, "masse_volumique": 1.84 g/mL})   # → 2.7193877551 mL
```

**Diluer** : `dilution(C mère, C fille, V fille)` donne le volume de
solution mère à prélever ; `dilution(C mère, V mère, V fille)` donne la
concentration de la solution fille.

```
dist dilution(1 M, 0.1 M, 100 mL)                # → 10 mL
dist dilution(0.5 M, 10 mL, 50 mL)               # → 0.1 M
dist facteur_dilution(1 M, 0.05 M)               # → 20
```

## Gaz parfaits

`gaz_parfait` reçoit trois grandeurs parmi la pression, le volume, la
quantité de matière et la température, et donne la quatrième (PV = nRT) :

```
dist gaz_parfait(1 mol, 0 °C, 1 atm)             # → 22.413969545 L
dist gaz_parfait(2 mol, 300 K, 50 L)             # → 0.997735514178 bar
dist gaz_parfait(1 bar, 24 L, 20 °C)             # → 0.984661954981 mol
dist volume_molaire(25 °C, 1 bar)                # → 24.789570296 L/mol
dist quantite(1 L, 20 °C, 1013 hPa)              # → 0.0415609400165 mol
```

## Équations de réaction

`reaction` lit une équation telle qu'elle est écrite ; `equilibrer` trouve
les plus petits coefficients entiers (calcul exact, quelle que soit la
taille de l'équation). Les flèches : `->`, `→`, `<=>`, `⇌`, `=`.

```
dist equilibrer("Fe + O2 -> Fe2O3")              # → 4 Fe + 3 O₂ → 2 Fe₂O₃
dist equilibrer("Al + HCl -> AlCl3 + H2")        # → 2 Al + 6 HCl → 2 AlCl₃ + 3 H₂
dist equilibrer("N2 + H2 <=> NH3")               # → N₂ + 3 H₂ ⇌ 2 NH₃
dist equilibrer("MnO4- + Fe2+ + H+ -> Mn2+ + Fe3+ + H2O")   # → MnO₄⁻ + 5 Fe²⁺ + 8 H⁺ → Mn²⁺ + 5 Fe³⁺ + 4 H₂O
dist equilibrer("méthane + dioxygène -> dioxyde de carbone + eau")   # → CH₄ + 2 O₂ → CO₂ + 2 H₂O
dist equilibrer("K4[Fe(CN)6] + KMnO4 + H2SO4 -> KHSO4 + Fe2(SO4)3 + MnSO4 + HNO3 + CO2 + H2O")   # → 10 K₄[Fe(CN)₆] + 122 KMnO₄ + 299 H₂SO₄ → 162 KHSO₄ + 5 Fe₂(SO₄)₃ + 122 MnSO₄ + 60 HNO₃ + 60 CO₂ + 188 H₂O
dist est_equilibree("2 H2 + O2 -> 2 H2O")        # → vrai
dist equilibrer("Fe -> O2")                      # → ✦ impossible d'équilibrer : l'élément Fe n'est que dans les réactifs
```

Les coefficients écrits sont gardés, ce qui permet les fractions
(`H2 + 1/2 O2 -> H2O`) et de choisir parmi plusieurs réactions mêlées :

```
dist equilibrer("H2 + 1/2 O2 -> H2O")            # → H₂ + 1/2 O₂ → H₂O
dist equilibrer("C + O2 -> 2 CO + CO2")          # → 3 C + 2 O₂ → 2 CO + CO₂
```

Une réaction a pour attributs `reactifs`, `produits`, `especes`,
`coefficients`, `equilibree`, `inverse` et `texte`. Les réactions
s'additionnent, se soustraient et se multiplient : c'est la **loi de
Hess**.

```
quet r1 <- reaction("C + O2 -> CO2")
quet r2 <- reaction("CO + 1/2 O2 -> CO2")
dist r1 - r2                                     # → C + 1/2 O₂ → CO
dist 2 * r2                                      # → 2 CO + O₂ → 2 CO₂
dist (r1 - r2).coefficients                      # → [1, 1/2, 1]
```

## Avancement

`avancement` part des quantités initiales (en moles, en grammes, ou
`"excès"`) et donne l'avancement maximal, le réactif limitant et l'état
final ; `tableau_avancement` dresse le tableau :

```
quet r <- reaction("2 H2 + O2 -> 2 H2O")
quet a <- avancement(r, {"H2": 3 mol, "O2": 1 mol})
dist a["x_max"]                                  # → 1 mol
dist a["limitant"]                               # → O₂
dist a["final"]                                  # → {H2: 1 mol, O2: 0 mol, H2O: 2 mol}
dist avancement("CH4 + 2 O2 -> CO2 + 2 H2O", {"CH4": 8 g, "O2": "excès"})["final"]   # → {CH4: 0 mol, O2: "excès", CO2: 0.498659851649 mol, H2O: 0.997319703297 mol}
dist rendement(1.6 g, 2 g)                       # → 80 %
```

```
dist tableau_avancement("2 H2 + O2 -> 2 H2O", {"H2": 3 mol, "O2": 1 mol})
```

affiche :

```text
Équation       2 H₂   + O₂    → 2 H₂O
État initial   3 mol    1 mol   0 mol
En cours       3 − 2x   1 − x   2x
État final     1 mol    0 mol   2 mol
x max = 1 mol ; réactif limitant : O₂
```

## Thermochimie

Les enthalpies standard de formation et les entropies molaires viennent
des valeurs clés du CODATA, complétées par les tables NIST-JANAF et le NIST
Chemistry WebBook (voir [Données et sources](#données-et-sources)).
Quand l'état n'est pas écrit, c'est l'état habituel à 25 °C : l'eau est
liquide, le dioxyde de carbone gazeux, les ions dissous.

```
dist enthalpie_formation("H2O")                  # → -285.83 kJ/mol
dist enthalpie_formation("H2O(g)")               # → -241.826 kJ/mol
dist entropie_molaire("O2")                      # → 205.152 J/(K·mol)
dist reaction_formation("C2H5OH")                # → 2 C(s) + 3 H₂(g) + 1/2 O₂(g) → C₂H₅OH(l)
dist enthalpie_reaction("CH4 + 2 O2 -> CO2 + 2 H2O")   # → -890.3 kJ/mol
dist enthalpie_reaction("CH4 + 2 O2 -> CO2 + 2 H2O(g)")   # → -802.292 kJ/mol
dist enthalpie_reaction("H2 + 1/2 O2 -> H2O", {"incertitude": vrai})   # → (-285.83 ± 0.04) kJ/mol
dist entropie_reaction("N2 + 3 H2 -> 2 NH3")     # → -198.109 J/(K·mol)
dist enthalpie_libre_reaction("N2 + 3 H2 -> 2 NH3")   # → -32.81380165 kJ/mol
dist enthalpie_libre_reaction("N2 + 3 H2 -> 2 NH3", 500 K)   # → 7.1745 kJ/mol
dist constante_equilibre("N2 + 3 H2 <=> 2 NH3")  # → 560698
dist temperature_inversion("CaCO3 -> CaO + CO2")   # → 1123.89464078 K
dist enthalpie_libre_formation("H2O")            # → -237.1403161 kJ/mol
```

Au-delà de 25 °C, ΔrH° et ΔrS° sont supposés constants (approximation
d'Ellingham).

## Équilibres

Le **quotient de réaction** prend les concentrations (mol/L) des espèces
dissoutes et les pressions (bar) des gaz ; les solides, les liquides purs
et l'eau solvant comptent pour 1. `sens_evolution` le compare à la
constante d'équilibre :

```
quet r <- reaction("CH3COOH + H2O <=> CH3COO- + H3O+")
dist quotient_reaction(r, {"CH3COOH": 0.1 M, "CH3COO-": 0.001 M, "H3O+": 0.001 M})   # → 1×10⁻⁵
dist sens_evolution(r, {"CH3COOH": 0.1 M, "CH3COO-": 0.001 M, "H3O+": 0.001 M}, 1.75e-5)   # → sens direct
```

## Acides et bases

`ph` calcule le pH en résolvant exactement l'électroneutralité de la
solution (autoprotolyse de l'eau comprise) : il n'y a pas
d'approximation « acide faible peu dissocié ».

```
dist ph(0.01 M, "HCl")                           # → 2.0
dist ph(0.1 M, "CH3COOH")                        # → 2.88
dist ph(0.1 M, "NH3")                            # → 11.12
dist ph(0.01 M, "NaOH")                          # → 12.0
dist ph(1e-8 M, "HCl")                           # → 6.98
dist ph(0.1 M, "NH4Cl")                          # → 5.12
dist ph(0.05 M, "Na2CO3")                        # → 11.5
dist ph(0.1 M, "H3PO4")                          # → 1.64
dist ph(1e-3 M)                                  # → 3.0
```

Pour un **mélange**, un dictionnaire des concentrations (les sels se
séparent d'eux-mêmes en leurs ions) :

```
dist ph({"CH3COOH": 0.1 M, "CH3COONa": 0.1 M})   # → 4.76
dist ph({"NH3": 0.1 M, "NH4Cl": 0.05 M})         # → 9.55
dist ph({"HCl": 0.1 M, "NaOH": 0.05 M})          # → 1.3
```

Pour un acide qui n'est pas dans la table, on donne son pKa (une liste
pour un polyacide), et au besoin la charge de sa forme acide et la forme
apportée :

```
dist ph(0.1 M, {"pKa": 4.2})                     # → 2.61
dist ph(0.1 M, {"pKa": 9.25, "charge": 1, "forme": "base"})   # → 11.12
```

Les constantes et la répartition des formes :

```
dist pka("CH3COOH")                              # → 4.756
dist pka("H3PO4")                                # → [2.16, 7.2, 12.32]
dist pka("HCl")                                  # → fort
dist ka("HF")                                    # → 0.000676083
dist pkb("NH3")                                  # → 4.75
dist distribution("CH3COOH", 4.756)              # → {CH3COOH: 50.00 %, CH3COO^-: 50.00 %}
dist predominance("H3PO4", 7)                    # → H₂PO₄⁻
dist diagramme_predominance("H2CO3")             # → pH 0 ── H₂CO₃ ── 6.35 ── HCO₃⁻ ── 10.33 ── CO₃²⁻ ── 14
dist concentration_h3o(3.5)                      # → 0.000316227766 mol/L
dist poh(0.01 M, "NaOH")                         # → 2.0
```

`CO2` dissous se confond avec `H2CO3`, et `SO2` avec `H2SO3`.

## Titrages

`titrage(titré, C, V, titrant, C')` calcule la courbe de pH et les
équivalences d'un titrage acide-base (polyacides compris) :

```
quet t <- titrage("CH3COOH", 0.1 M, 20 mL, "NaOH", 0.1 M)
dist t["volume_equivalence"]                     # → 20 mL
dist t["ph_equivalence"]                         # → 8.73
dist t["ph_demi_equivalence"]                    # → 4.76
dist t["ph_initial"]                             # → 2.88
dist t["indicateurs"]                            # → ["rouge de crésol", "bleu de thymol (2e zone)", "phénolphtaléine"]
quet h <- titrage("H3PO4", 0.1 M, 10 mL, "NaOH", 0.1 M)
dist [e["volume"] por cadhuna e in h["equivalences"]]   # → [10 mL, 20 mL, 30 mL]
```

`t["volumes"]` et `t["ph"]` sont les points de la courbe : on la trace
avec `nuage` (voir [MATHS.md](MATHS.md)) :

```text
figure({"titre": "Titrage de l'acide éthanoïque"})
nuage(t["volumes"], t["ph"], {"relier": vrai})
afficher_figure()
```

Les indicateurs colorés : `indicateurs()` (tous, avec leur zone de
virage), `indicateurs(8.7)` (ceux qui virent à ce pH), `indicateur(8.7)`
(le mieux centré) :

```
dist indicateurs(8.7)                            # → ["rouge de crésol", "bleu de thymol (2e zone)", "phénolphtaléine"]
dist indicateur(8.7)                             # → bleu de thymol (2e zone)
dist indicateur(4)                               # → hélianthine
```

## Solubilité

```
dist ksp("AgCl")                                 # → 1.77×10⁻¹⁰
dist solubilite("AgCl")                          # → 1.33041×10⁻⁵ mol/L
dist solubilite("AgCl", {"Cl-": 0.1 M})          # → 1.77×10⁻⁹ mol/L
dist solubilite("Ca(OH)2")                       # → 0.0107865 mol/L
dist precipite("AgCl", {"Ag+": 1e-4 M, "Cl-": 1e-4 M})   # → vrai
dist precipite("AgCl", {"Ag+": 1e-6 M, "Cl-": 1e-6 M})   # → faux
```

## Oxydoréduction

Un **couple** s'écrit « oxydant/réducteur ». Fari connaît les potentiels
standard de plus de 300 demi-équations. Pour un couple absent de la table,
il construit lui-même la demi-équation, avec l'eau, H⁺ et les électrons
(ou OH⁻ en milieu basique) :

```
dist potentiel_standard("Cu2+/Cu")               # → 0.337 V
dist potentiel_standard("MnO4-/Mn2+")            # → 1.51 V
dist demi_equation("MnO4-/Mn2+")                 # → MnO₄⁻ + 8 H⁺ + 5 e⁻ = Mn²⁺ + 4 H₂O
dist demi_equation("Cr2O7^2-/Cr3+")              # → Cr₂O₇²⁻ + 14 H⁺ + 6 e⁻ = 2 Cr³⁺ + 7 H₂O
dist demi_equation("SO4^2-/SO2")                 # → SO₄²⁻ + 4 H⁺ + 2 e⁻ = SO₂(aq) + 2 H₂O
dist demi_equation("SO4^2-/SO2", {"milieu": "basique"})   # → SO₄²⁻ + 2 H₂O + 2 e⁻ = SO₂ + 4 OH⁻
dist couple("Fe3+/Fe2+")["electrons"]            # → 1
dist demi_equation("Cu/Cu2+")                    # → ✦ dans « Cu/Cu²⁺ », l'oxydant s'écrit en premier : « Cu²⁺/Cu »
```

`equation_redox` combine deux couples : l'oxydant le plus fort (potentiel
le plus haut) réagit sur le réducteur le plus fort.

```
dist equation_redox("MnO4-/Mn2+", "Fe3+/Fe2+")   # → MnO₄⁻ + 8 H⁺ + 5 Fe²⁺ → Mn²⁺ + 4 H₂O + 5 Fe³⁺
dist equation_redox("Zn2+/Zn", "Cu2+/Cu")        # → Cu²⁺ + Zn(s) → Cu(s) + Zn²⁺
dist equation_redox("I2/I-", "S4O6^2-/S2O3^2-")  # → I₂(s) + 2 S₂O₃²⁻ → 2 I⁻ + S₄O₆²⁻
```

Une **pile** : ses pôles, sa force électromotrice, sa réaction de
fonctionnement. Avec les concentrations, la formule de Nernst :

```
quet p <- pile("Zn2+/Zn", "Cu2+/Cu")
dist p["pole_positif"]                           # → Cu²⁺/Cu
dist p["fem"]                                    # → 1.0988 V
dist p["equation"]                               # → Cu²⁺ + Zn(s) → Cu(s) + Zn²⁺
dist pile("Zn2+/Zn", "Cu2+/Cu", {"Zn2+": 0.1 M, "Cu2+": 0.01 M})["fem"]   # → 1.0692203 V
dist potentiel("Cu2+/Cu", {"Cu2+": 0.01 M})      # → 0.27784065 V
dist potentiel("MnO4-/Mn2+", {"MnO4-": 0.01 M, "Mn2+": 0.01 M}, {"pH": 2})   # → 1.3206901 V
```

Les **nombres d'oxydation**, par les règles usuelles (une valeur
fractionnaire est un nombre d'oxydation moyen) :

```
dist nombres_oxydation("KMnO4")                  # → {O: -2, K: 1, Mn: 7}
dist nombres_oxydation("Cr2O7^2-")               # → {O: -2, Cr: 6}
dist nombres_oxydation("H2O2")                   # → {H: 1, O: -1}
dist nombres_oxydation("Fe3O4")                  # → {O: -2, Fe: 8/3}
dist nombres_oxydation("C2H5OH")                 # → {H: 1, C: -2, O: -2}
```

## Cinétique

```
dist cinetique(1, 0.1 M, 0.02 s⁻¹, 30 s)         # → 0.0548811636094 M
dist temps_demi_reaction(1, 0.1 M, 0.02 s⁻¹)     # → 34.657359028 s
dist temps_demi_reaction(2, 0.1 M, 0.5 L/(mol·s))   # → 20 s
dist arrhenius(1e13 s⁻¹, 80 kJ/mol, 25 °C)       # → 0.0965175687946 s⁻¹
dist energie_activation(0.01 s⁻¹, 300 K, 0.04 s⁻¹, 320 K)   # → 55.3262046878 kJ/mol
```

`ordre_reaction(temps, concentrations)` ajuste C, ln C et 1/C en fonction
du temps et garde l'ordre qui s'aligne le mieux :

```
quet t <- [0 s, 10 s, 20 s, 30 s, 40 s]
quet c <- [0.100 M, 0.0819 M, 0.0670 M, 0.0549 M, 0.0449 M]
quet o <- ordre_reaction(t, c)
dist o["ordre"]                                  # → 1
dist o["k"]                                      # → 0.020014504 s⁻¹
```

## Noyaux et radioactivité

Un nucléide s'écrit `"C-14"`, `"14C"`, `"carbone 14"`, `"U-235"` ou
`"Tc-99m"` (isomère). Les demi-vies et les modes de désintégration sont
ceux de NUBASE2020 :

```
quet c14 <- nucleide("C-14")
dist c14                                         # → ¹⁴C
dist [c14.protons, c14.neutrons]                 # → [6, 8]
dist c14.demi_vie                                # → 5700 a
dist c14.desintegration                          # → β⁻
dist c14.fils                                    # → ¹⁴N
dist demi_vie("U-238")                           # → 4.463×10⁹ a
dist demi_vie("Tc-99m")                          # → 6.0066 h
dist demi_vie("I-131", {"incertitude": vrai})    # → (8.0249 ± 0.0006) j
dist isotopes("C")                               # → [¹²C, ¹³C, ¹⁴C]
dist nucleide("C-12").stable                     # → vrai
```

```
quet d <- desintegration("U-238")
dist d["equation"]                               # → ²³⁸₉₂U → ²³⁴₉₀Th + ⁴₂He
dist d["energie"]                                # → 4.2697323 MeV
dist desintegration("C-14")["equation"]          # → ¹⁴₆C → ¹⁴₇N + ⁰₋₁e + ν̄ₑ
dist desintegration("F-18")["equation"]          # → ¹⁸₉F → ¹⁸₈O + ⁰₊₁e + νₑ
dist desintegration("K-40", {"mode": "β⁻"})["fils"]   # → ⁴⁰Ca
dist chaine_desintegration("U-238")              # → [²³⁸U, ²³⁴Th, ²³⁴Pa, ²³⁴U, ²³⁰Th, ²²⁶Ra, ²²²Rn, ²¹⁸Po, ²¹⁴Pb, ²¹⁴Bi, ²¹⁴Po, ²¹⁰Pb, ²¹⁰Bi, ²¹⁰Po, ²⁰⁶Pb]
dist energie_liaison("Fe-56")                    # → 492.259228 MeV
dist energie_liaison_par_nucleon("Fe-56")        # → 8.79034335 MeV
```

La **décroissance**, l'**activité** et la **datation** :

```
dist decroissance(1000, "C-14", 11400 a)         # → 250.0
dist decroissance(100 mg, 8 j, 24 j)             # → 12.5 mg
dist constante_radioactive("C-14")               # → 3.85342258344×10⁻¹² s⁻¹
dist activite(1 g, "Ra-226")                     # → 3.65766918139×10¹⁰ Bq
dist datation(25 %, "C-14")                      # → 11400 a
```

## Chimie organique : SMILES

`smiles` lit une molécule écrite en SMILES, la notation des bases de
données de chimie :

```
dist smiles("CCO")                               # → C₂H₆O
dist smiles("c1ccccc1").nom                      # → benzène
dist smiles("CC(=O)Oc1ccccc1C(=O)O").masse_molaire   # → 180.159 g/mol
dist smiles("Cn1cnc2c1c(=O)n(C)c(=O)n2C")        # → C₈H₁₀N₄O₂
dist insaturations("C6H6")                       # → 4
dist insaturations(smiles("C1CCCCC1"))           # → 1
```

## Données et sources

- **Éléments** : masses atomiques et leur incertitude de l'IUPAC (CIAAW,
  valeurs abrégées) ; électronégativité, rayons, énergies d'ionisation,
  affinités électroniques, états d'oxydation, températures de fusion et
  d'ébullition, masses volumiques, dates de découverte : PubChem (NCBI).
- **Nucléides** : masses (AME 2020) et compositions isotopiques du NIST ;
  demi-vies et modes de désintégration de NUBASE2020 (Kondev et al., 2021,
  où 1 an = 365,2422 jours).
- **Thermochimie** (25 °C, 1 bar) : valeurs clés du CODATA (Cox, Wagman,
  Medvedev, 1989), avec leurs incertitudes ; métaux dans leur état de
  référence : tables NIST-JANAF (Chase, 1998) ; autres corps : NIST
  Chemistry WebBook (valeur de synthèse quand il y en a une), sinon les
  fiches de Wikipédia (d'après le CRC Handbook).
- **Potentiels standard** : la table de Wikipédia « Standard electrode
  potential (data page) », d'après surtout le CRC Handbook (87e édition) ;
  Fari n'en garde que les demi-équations équilibrées.
- **pKa et produits de solubilité** (25 °C sauf mention) : fiches de
  Wikipédia, d'après le CRC Handbook, Harris et Perrin.
- **Indicateurs colorés** : Wikipédia, « pH indicator ».

Les tables sont produites par `outils/donnees_chimie.fari` et
`outils/tables_chimie.fari`, à partir des sources que télécharge
`outils/telecharger_sources.fari`.

## Bon à savoir

- Les solutions sont supposées idéales : l'activité d'une espèce dissoute
  est sa concentration en mol/L.
- Dans un calcul de pH, un ion donné seul est accompagné d'un ion
  spectateur (Na⁺ ou Cl⁻) qui le neutralise. Les ions métalliques sont
  comptés comme spectateurs (leur caractère acide est négligé).
- L'ion S²⁻ ne se forme pas dans l'eau : H₂S n'y a qu'une acidité.
- `pile` garde son sens de structure de données (`pile()`, `pile([1, 2])`).
  Elle ne désigne une pile électrochimique que si on lui donne deux
  couples, comme `pile("Zn2+/Zn", "Cu2+/Cu")`.
  `pile_electrochimique` fonctionne dans tous les cas.
- `noyau` et `equation` gardent leur sens mathématique (noyau d'une
  matrice, équation symbolique) : on écrit `nucleide`, `reaction` ou
  `equation_chimique`.
