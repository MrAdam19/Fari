# Biologie en Fari

Fari manipule les **séquences** d'ADN, d'ARN et de protéines : complément,
transcription, traduction (plusieurs codes génétiques), cadres de lecture,
gènes (ORF), motifs, enzymes de restriction, température de fusion des
amorces, mutations et leurs effets, **alignements** (Needleman-Wunsch,
Smith-Waterman, BLOSUM62), fichiers FASTA. Il calcule les propriétés des
protéines (masse, formule chimique, point isoélectrique, hydropathie). Il
fait de la **génétique** (croisements, échiquiers, Hardy-Weinberg, test du
khi-deux) et de la **dynamique des populations** (croissance,
proies-prédateurs, épidémies), ainsi que de la cinétique enzymatique.

Les programmes de [`exemples/biologie/`](exemples/biologie/) montrent tout
cela en action.

- [Premier aperçu](#premier-aperçu)
- [Séquences](#séquences)
- [Transcription et traduction](#transcription-et-traduction)
- [Gènes, motifs, restriction](#gènes-motifs-restriction)
- [Amorces](#amorces)
- [Mutations](#mutations)
- [Alignements](#alignements)
- [Protéines](#protéines)
- [Fichiers FASTA](#fichiers-fasta)
- [Génétique](#génétique)
- [Populations](#populations)
- [Enzymes](#enzymes)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
quet gene <- adn("ATGGCCATTGTAATGGGCCGCTGAAAGGGTGCCCGATAG")
dist transcrire(gene)                            # → ARN AUGGCCAUUGUAAUGGGCCGCUGAAAGGGUGCCCGAUAG
dist traduire(gene, {"arret": vrai})             # → protéine MAIVMGR
dist gc(gene)                                    # → 56.41 %
dist croisement("AaBb", "AaBb")["rapport"]       # → 9:3:3:1
dist aligner(adn("GATTACA"), adn("GCATGCA"))["alignement"]   # → GATTACA / |  | || / GCATGCA
```

## Séquences

`adn`, `arn` et `proteine` créent une séquence (les espaces et les
chiffres sont ignorés, les minuscules acceptées, les codes ambigus de
l'IUPAC permis) ; `sequence` devine la nature :

```
quet s <- adn("atg gcc att gta")
dist s                                           # → ADN ATGGCCATTGTA
dist s.longueur                                  # → 12
dist longueur(s)                                 # → 12
dist sequence("AUGGCC")                          # → ARN AUGGCC
dist sequence("MKWVTF")                          # → protéine MKWVTF
dist adn("ATGU")                                 # → ✦ U appartient à l'ARN
dist complement(adn("ATGC"))                     # → ADN TACG
dist complement_inverse(adn("ATGCGT"))           # → ADN ACGCAT
dist composition(adn("AATGCC"))                  # → {A: 2, C: 2, G: 1, T: 1}
dist gc(adn("ATGCGC"))                           # → 66.67 %
```

Les attributs : `sorte`, `texte`, `longueur`, `nom`, `gc`, `formule`,
`masse_molaire`, `complement`, `complement_inverse`.

## Transcription et traduction

`transcrire` lit le brin codant (T devient U) ; avec
`{"brin": "matrice"}`, le brin donné est le brin transcrit.
`traduire` suit le code génétique standard, ou une autre table du NCBI
(`{"table": 2}` : mitochondries des vertébrés ; 4 : mycoplasmes ; 11 :
bactéries) ; `"cadre"` choisit le cadre de lecture (1 à 3, ou −1 à −3 sur
le brin complémentaire) et `"arret"` s'arrête au premier codon stop.

```
quet g <- adn("ATGGCCATTGTAATGGGCCGCTGAAAGGGTGCCCGATAG")
dist transcrire(g)                               # → ARN AUGGCCAUUGUAAUGGGCCGCUGAAAGGGUGCCCGAUAG
dist transcrire(complement_inverse(g), {"brin": "matrice"}) == transcrire(g)   # → vrai
dist traduire(g)                                 # → protéine MAIVMGR*KGAR*
dist traduire(g, {"arret": vrai})                # → protéine MAIVMGR
dist traduire(adn("ATGAGATGA"), {"table": 2})    # → protéine M*W
dist retrotranscrire(arn("AUGGCC"))              # → ADN ATGGCC
dist cadres_lecture(adn("ATGAAATTTGGG"))         # → {+1: "MKFG", +2: "*NL", +3: "EIW", -1: "PKFH", -2: "PNF", -3: "QIS"}
dist codons(adn("ATGAAATTT"))                    # → ["ATG", "AAA", "TTT"]
dist code_genetique()["TGG"]                     # → W
```

## Gènes, motifs, restriction

`orfs` cherche les cadres ouverts de lecture (d'un codon start au premier
stop) sur les deux brins, des plus longs aux plus courts ; `"longueur_min"`
compte les acides aminés (30 par défaut).

```
quet o <- orfs(adn("CCATGAAATTTTAGCCATGCCCTAA"), {"longueur_min": 2})
dist longueur(o)                                 # → 2
dist o[1]                                        # → {debut: 3, fin: 14, brin: "+", cadre: 3, longueur: 3, proteine: protéine MKF}
```

`chercher_motif` donne les positions (la première base est la n° 1) ; les
codes de l'IUPAC servent de jokers (`R` = A ou G, `N` = n'importe
laquelle…) :

```
dist chercher_motif(adn("GAATTCAAGAATTC"), "GAATTC")   # → [1, 9]
dist chercher_motif(adn("ACGTACGT"), "RCG")      # → [1, 5]
dist chercher_motif(proteine("MKTAYMKV"), "MK")  # → [1, 6]
```

**Enzymes de restriction** (sites et positions de coupure de REBASE) :
`sites_restriction` donne, pour chaque enzyme, les positions après
lesquelles le brin est coupé ; `digerer` les longueurs des fragments (de
la plus grande à la plus petite ; `{"circulaire": vrai}` pour un
plasmide).

```
quet d <- adn("AAGAATTCAAGGATCCAA")
dist sites_restriction(d, ["EcoRI", "BamHI"])    # → {EcoRI: [3], BamHI: [11]}
dist digerer(d, ["EcoRI", "BamHI"])              # → [8, 7, 3]
dist digerer(d, "EcoRI", {"circulaire": vrai})   # → [18]
dist enzymes_restriction()["EcoRI"]              # → G^AATTC
```

## Amorces

La température de fusion d'une amorce se calcule par la méthode des **plus
proches voisins** (SantaLucia, 1998), avec correction de sel (50 mM de
Na⁺ et 250 nM d'amorce par défaut), ou par la règle de Wallace :

```
dist temperature_fusion(adn("AGCGTACGTAGCTAGCTAGC"))   # → 55.6 °C
dist temperature_fusion(adn("AGCGTACGTAGCTAGCTAGC"), {"sel": 100 mM, "concentration": 500 nM})   # → 59.9 °C
dist temperature_fusion(adn("ATGCATGC"), {"methode": "wallace"})   # → 24 °C
```

## Mutations

```
dist mutations(adn("ATGAAACCC"), adn("ATGGAACCT"))   # → [{position: 4, avant: "A", apres: "G", type: "transition"}, {position: 9, avant: "C", apres: "T", type: "transition"}]
dist effet_mutation(adn("ATGAAATTTTAA"), adn("ATGGAATTTTAA"))   # → {type: "faux-sens", proteine_avant: "MKF", proteine_apres: "MEF", changements: ["Lys2Glu"]}
dist effet_mutation(adn("ATGAAATTTTAA"), adn("ATGAAGTTTTAA"))["type"]   # → silencieuse
dist effet_mutation(adn("ATGAAATTTTAA"), adn("ATGTAATTTTAA"))["type"]   # → non-sens
dist effet_mutation(adn("ATGAAATTTTAA"), adn("ATGAATTTTAA"))["type"]   # → décalage du cadre de lecture
```

`effet_mutation` traduit les deux gènes depuis leur premier codon et
compare les protéines : silencieuse, faux-sens (avec les changements,
comme `Lys2Glu`), non-sens, décalage du cadre de lecture, insertion ou
délétion sans décalage.

## Alignements

`aligner(a, b)` fait un alignement **global** (Needleman-Wunsch) ;
`{"mode": "local"}` un alignement **local** (Smith-Waterman). Les trous
coûtent `"ouverture"` puis `"extension"` par position de plus (pénalités
affines, méthode de Gotoh). Les protéines sont notées avec la matrice
**BLOSUM62** (ouverture 11, extension 1) ; les acides nucléiques avec
`"identique"` (+1) et `"different"` (−1), ouverture 2.

```
quet al <- aligner(adn("GATTACA"), adn("GCATGCA"))
dist al["score"]                                 # → 1
dist al["identite"]                              # → 57.14 %
dist aligner(adn("ACGTTT"), adn("ACGT"))["b"]    # → ACG--T
quet lp <- aligner(proteine("HEAGAWGHEE"), proteine("PAWHEAE"), {"mode": "local"})
dist lp["alignement"]                            # → HEA / ||| / HEA
dist [lp["score"], lp["debut_a"], lp["debut_b"]] # → [17, 1, 4]
```

Dans `"alignement"`, `|` marque deux résidus identiques et `:` deux
résidus différents mais de score positif.

## Protéines

La masse molaire et la formule chimique viennent des formules des acides
aminés et des masses atomiques de la chimie (voir [CHIMIE.md](CHIMIE.md)) ;
toutes les fonctions de chimie qui attendent une espèce acceptent une
séquence.

```
quet p <- proteine("MKWVTFISLLLLFSSAYS")
dist masse_molaire(p)                            # → 2106.556 g/mol
dist formule_brute(proteine("GG"))               # → C₄H₈N₂O₃
dist masse_molaire(adn("ATGC"))                  # → 1173.834 g/mol
dist point_isoelectrique(proteine("FVNQHLCGSHLVEALYLVCGERGFFYTPKT"))   # → 7.42
dist charge_proteine(proteine("KKKDE"), 7)       # → 0.98
dist hydropathie(p)                              # → 1.289
dist profil_hydropathie(proteine("AAAAAKKKKK"), 5)   # → [1.8, 0.66, -0.48, -1.62, -2.76, -3.9]
dist coefficient_extinction(proteine("MWWYC"))   # → {cysteines_reduites: 12490 L/(mol·cm), cystines: 12490 L/(mol·cm)}
dist acide_amine("W")                            # → {code: "W", abreviation: "Trp", nom: "tryptophane", classe: "apolaire", essentiel: vrai, hydropathie: -0.9, pka_chaine: nul, formule: "C₁₁H₁₂N₂O₂", masse_molaire: 204.229 g/mol}
dist acide_amine("lysine")["abreviation"]        # → Lys
dist longueur(acides_amines())                   # → 20
```

Le point isoélectrique et la charge utilisent les pKa d'EMBOSS (extrémités
8,6 et 3,6) ; d'autres logiciels (ExPASy) prennent d'autres valeurs et
peuvent différer de quelques dixièmes. L'hydropathie est la moyenne de
l'échelle de Kyte et Doolittle (GRAVY) ; le coefficient d'extinction à
280 nm suit Pace et al. (1995).

## Fichiers FASTA

`lire_fasta` lit un texte ou un fichier ; `ecrire_fasta(séquences,
chemin)` rend le texte et l'écrit dans le fichier si un chemin est donné.

```
quet v <- lire_fasta(">gene1 premier\nATGAAA\nTTTTAA\n>p1\nMKV")
dist v                                           # → [ADN ATGAAATTTTAA, protéine MKV]
dist v[1].nom                                    # → gene1 premier
dist ecrire_fasta(adn("ACGT", {"nom": "court"})).diviser("\n")   # → [">court", "ACGT", ""]
```

## Génétique

Un **génotype** s'écrit avec une lettre par allèle, la majuscule étant
dominante (`"Aa"`, `"AaBb"`) ; les gènes sont supposés indépendants. Les
gènes portés par le chromosome X s'écrivent `X^A`, `X^a` et `Y`.

```
quet c <- croisement("Aa", "Aa")
dist c["genotypes"]                              # → {Aa: 50.00 %, AA: 25.00 %, aa: 25.00 %}
dist c["phenotypes"]                             # → {[A]: 75.00 %, [a]: 25.00 %}
dist c["rapport"]                                # → 3:1
dist croisement("AaBb", "AaBb")["rapport"]       # → 9:3:3:1
dist croisement("AaBb", "aabb")["phenotypes"]    # → {[A] [B]: 25.00 %, [A] [b]: 25.00 %, [a] [B]: 25.00 %, [a] [b]: 25.00 %}
dist croisement("Rr", "Rr", {"codominance": "R"})["phenotypes"]   # → {[Rr]: 50.00 %, [R]: 25.00 %, [r]: 25.00 %}
dist croisement("X^A X^a", "X^a Y")["phenotypes"]   # → {♀ [A]: 25.00 %, ♀ [a]: 25.00 %, ♂ [A]: 25.00 %, ♂ [a]: 25.00 %}
dist echiquier("Aa", "Aa")
```

`echiquier` dessine l'échiquier de croisement :

```text
♀ \ ♂ │ A  │ a
A     │ AA │ Aa
a     │ Aa │ aa
```

**Hardy-Weinberg** : depuis la fréquence p d'un allèle, ou depuis les
effectifs observés (avec un test du khi-deux) :

```
dist hardy_weinberg(0.7)                         # → {p: 0.7, q: 0.3, homozygotes_dominants: 49.00 %, heterozygotes: 42.00 %, homozygotes_recessifs: 9.000 %}
quet hw <- hardy_weinberg({"AA": 298, "Aa": 489, "aa": 213})
dist [hw["p"], hw["q"], hw["equilibre"]]         # → [0.5425, 0.4575, vrai]
```

**Test du khi-deux** de conformité : les attendus en effectifs, en
proportions ou en rapport (Mendel, petits pois) :

```
quet k <- test_khi2([315, 108, 101, 32], [9, 3, 3, 1])
dist [k["khi2"], k["ddl"], k["p_valeur"], k["conforme"]]   # → [0.470024, 3, 0.9254, vrai]
```

Avec un tableau seul (une ligne par groupe), `test_khi2` teste si la
répartition est la même dans tous les groupes : voir
[`BIOSTATISTIQUE.md`](BIOSTATISTIQUE.md#tableaux-deffectifs).

## Populations

```
dist croissance_exponentielle(100, 0.1 / 1 j, 10 j)   # → 271.8281828459
dist croissance_logistique(10, 0.5, 1000, 10)    # → 599.859601813
dist temps_doublement(0.693 / 1 h)               # → 1.00021238176 h
```

`lotka_volterra(proies, prédateurs, {…})` (x' = αx − βxy, y' = δxy − γy)
et `modele_sir(sains, infectés, {…})` (épidémie : β transmission,
γ guérison) rendent les séries de valeurs, à tracer avec `nuage` :

```
quet lv <- lotka_volterra(40, 9, {"alpha": 0.1, "beta": 0.02, "gamma": 0.3, "delta": 0.01, "duree": 100})
dist longueur(lv["t"])                           # → 1001
dist [arrondir(max(lv["proies"])), arrondir(max(lv["predateurs"]))]   # → [47, 10]
quet ep <- modele_sir(999, 1, {"beta": 0.3, "gamma": 0.1, "duree": 160})
dist ep["r0"]                                    # → 3.0
dist ep["pic"]                                   # → {t: 38.4, infectes: 300.793}
dist arrondir(ep["touches"])                     # → 941
```

## Enzymes

```
dist michaelis_menten(10 µM/s, 5 µM, 5 µM)       # → 5 µM/s
quet m <- ajuster_michaelis_menten([1 µM, 2 µM, 5 µM, 10 µM, 20 µM], [1.67 µM/s, 2.86 µM/s, 5 µM/s, 6.67 µM/s, 8 µM/s])
dist m["vmax"].chiffres(3)                       # → 10.0 µM/s
dist m["km"].chiffres(3)                         # → 4.99 µM
```

L'ajustement part de la droite de Lineweaver-Burk, puis minimise les
écarts sur les vitesses elles-mêmes (moindres carrés non linéaires).

## Bon à savoir

- Les positions commencent à 1, comme les listes de Fari.
- `transcrire` reste la transcription musicale d'un enregistrement (voir
  [MUSIQUE.md](MUSIQUE.md)) ; il ne transcrit l'ADN que pour une séquence
  ou un texte fait de bases.
- Les masses des acides nucléiques sont celles de brins linéaires sans
  phosphate en 5′ (5′-OH, 3′-OH).
- Sources : code génétique et numéros des tables du NCBI ; BLOSUM62 du
  NCBI ; enzymes de restriction de REBASE ; paramètres des plus proches
  voisins de SantaLucia (PNAS, 1998) ; échelle de Kyte et Doolittle
  (1982) ; pKa d'EMBOSS ; coefficients d'extinction de Pace et al. (1995).
