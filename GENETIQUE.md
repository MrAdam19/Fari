# Médecine en Fari : génétique des familles

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu cette page ni ses fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Cinq fonctions pour apprendre comment on situe un gène, et comment on mesure
la ressemblance dans les familles. À lire d'abord :
[ce qu'elles ne font pas](#ce-que-ces-fonctions-ne-font-pas). Les règles
communes (unités, résultats indéfinis) et les autres pages sont dans
[`MEDECINE.md`](MEDECINE.md) ; les croisements, l'échiquier et la loi de Hardy
et Weinberg sont dans [`BIOLOGIE.md`](BIOLOGIE.md#génétique).

- [Ce que ces fonctions ne font pas](#ce-que-ces-fonctions-ne-font-pas)
- [Score LOD](#score-lod)
- [Distance génétique](#distance-génétique)
- [Déséquilibre de liaison](#déséquilibre-de-liaison)
- [Héritabilité : les jumeaux](#héritabilité--les-jumeaux)
- [Héritabilité : parents et enfants](#héritabilité--parents-et-enfants)
- [Données de chaque fonction](#données-de-chaque-fonction)
- [Sources](#sources)

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur. **Toutes les données sont inventées**, sauf celles reprises d'une
publication, qui est alors citée.

## Ce que ces fonctions ne font pas

Cette page sert à **apprendre les lois de l'hérédité**, avec des données
inventées ou publiées. Elle ne sert pas à étudier sa propre famille.

- **Aucun risque.** Aucun nombre n'est le risque d'avoir ou de transmettre
  une maladie, ni pour une personne, ni pour un enfant à naître, ni pour une
  famille réelle.
- **Aucun diagnostic.** Aucune fonction ne dit si quelqu'un est malade ou
  porteur d'un gène.
- **Aucun conseil génétique.** Rien ici n'aide à décider d'avoir un enfant,
  de passer un test ou de suivre un traitement. Ces questions se posent à un
  médecin généticien.

| Fonction | Ce que dit le résultat | Ce qu'il ne dit pas |
|----------|------------------------|---------------------|
| `score_lod` | si deux gènes semblent voisins sur un chromosome | ce qu'un enfant a reçu, ou recevra |
| `distance_genetique` | la distance entre deux gènes, selon un modèle | ce qu'une famille transmettra |
| `desequilibre_liaison` | si deux allèles vont ensemble dans une population | ce que porte une personne |
| `heritabilite_jumeaux` | la part des différences liée aux gènes, dans un groupe | la part des gènes chez une personne |
| `heritabilite_parents` | la même part, d'après plusieurs familles | ce que sera un enfant |

## Score LOD

Deux gènes voisins sur un chromosome sont presque toujours transmis
ensemble. Un enfant qui ne les a pas reçus ensemble est un
**recombinant** ; le **taux de recombinaison** θ va de 0 (toujours ensemble)
à 50 % (aucun lien).

`score_lod(familles, {"taux": θ})` cherche le taux qui explique le mieux les
enfants observés, et le compare à l'absence de lien.

> Formule : Z(θ) = log₁₀ [ L(θ) / L(½) ], avec L(θ) = θ^R · (1 − θ)^N
>
> R recombinants, N non-recombinants. Phase inconnue : moyenne de L pour les
> deux phases possibles.

```
quet r <- score_lod({"recombinants": 1, "non_recombinants": 5})
dist r["taux"]                                   # → 16.67 %
dist r["lod"]                                    # → 0.632122
dist score_lod({"recombinants": 1, "non_recombinants": 5, "phase": "inconnue"})["lod"]   # → 0.331798
dist score_lod({"recombinants": 1, "non_recombinants": 6}, {"taux": 10 %})["lod_au_taux"]   # → 0.832665
```

Ces trois cas sont ceux des cours de NYU (0,632 et 0,332) et du MIT (0,83).
La **phase** dit quels allèles l'un des parents a reçus ensemble. On la
connaît quand on a examiné les grands-parents ; sinon, on ne sait pas
lesquels des enfants sont les recombinants, et la famille instruit moins.

Les LOD de familles différentes **s'ajoutent** :

```
quet trois <- [{"recombinants": 1, "non_recombinants": 9}, {"recombinants": 0, "non_recombinants": 6, "phase": "inconnue"}, {"recombinants": 2, "non_recombinants": 10}]
quet r <- score_lod(trois)
dist r["taux"]                                   # → 10.71 %
dist r["lod"]                                    # → 3.98725
dist r["lod_familles"]                           # → [1.5973, 1.20984, 1.18011]
dist r["intervalle"]                             # → [2.360 %, 27.19 %]
```

`intervalle` : les taux dont le LOD est à moins d'une unité du sommet.

**Limites.** Un LOD de 3 (un rapport de 1000 pour 1) est l'usage pour parler
de liaison quand on n'a essayé qu'un seul marqueur ; avec des centaines de
marqueurs essayés, il en faut davantage. Fari ne tranche pas. On suppose
que chaque enfant est bien classé : un génotype mal lu, ou un gène qui ne se
manifeste pas toujours, faussent le résultat. Le calcul porte
sur deux positions à la fois. L'intervalle « à une unité » n'a pas toujours
la même confiance ; il est peu sûr avec peu d'enfants.

Sources : Morton, 1955 ; cours de NYU, du MIT, de Carnegie Mellon et de
l'université du Wisconsin.

## Distance génétique

`distance_genetique(taux)` ou `distance_genetique({"centimorgans": d})` :
passer d'un taux de recombinaison à une distance sur la carte, et l'inverse.
Un centimorgan vaut à peu près 1 % de recombinaison, tant que la distance est
petite.

> Haldane : d = −50 · ln(1 − 2θ) — les échanges ne se gênent pas
>
> Kosambi : d = 25 · ln[(1 + 2θ) / (1 − 2θ)] — un échange en gêne un autre
> tout près

```
quet r <- distance_genetique(10 %)
dist r["centimorgans"]                           # → {haldane: 11.1572, kosambi: 10.1366}
dist distance_genetique({"centimorgans": 50})["taux"]   # → {haldane: 31.61 %, kosambi: 38.08 %}
```

Les taux de deux morceaux voisins **ne s'ajoutent pas** : deux échanges
s'annulent. Les distances, elles, s'ajoutent. Une liste donne le total :

```
quet r <- distance_genetique([7 %, 10 %])
dist r["centimorgans"]["haldane"]                # → 18.6983
dist r["taux"]["haldane"]                        # → 15.60 %
```

Et non 17 % : c'est l'exemple du cours de Wageningen (0,07 et 0,10 donnent
0,156).

`cM` est pour Fari la **centimolaire**, une concentration ; un centimorgan
s'écrit donc toujours avec son nom :

```
dist distance_genetique(10 cM)                   # → ✦ centimolaire
dist distance_genetique(50 %)["centimorgans"]    # → {haldane: nul, kosambi: nul}
```

**Limites.** Ce sont deux modèles, pas deux mesures ; celui de Kosambi est
plus proche de ce qu'on voit chez l'humain. Une distance génétique n'est pas
une longueur d'ADN : le rapport des deux change le long des chromosomes, et
entre les femmes et les hommes.

Sources : cours de Wageningen et de l'université du Wisconsin ; Kosambi,
1943.

## Déséquilibre de liaison

`desequilibre_liaison(tableau)` : dans une **population**, deux allèles se
trouvent-ils ensemble plus souvent que par hasard ?

> D = p(AB) − p(A) · p(B)
>
> D′ = |D| / le plus grand |D| que permettent les fréquences des allèles
>
> r² = D² / [p(A) · p(a) · p(B) · p(b)]

Un tableau **2 × 2** compte des chromosomes : `[[AB, Ab], [aB, ab]]`.

```
quet r <- desequilibre_liaison([[277, 37], [159, 16]])
dist r["d"]                                      # → -0.00606806
dist r["r2"]                                     # → 0.00165808
dist r["khi2"]                                   # → 0.8108
dist r["p_valeur"]                               # → 0.367884
```

Ce sont les nombres d'un cours de Brown (0,0061 ; 0,001659 ; 0,81 ; 0,37).
Le signe de D dépend seulement de l'allèle qu'on appelle A.

D′ et r² ne disent pas la même chose. Ici, `a` n'est jamais avec `B`, donc D′
vaut 1 ; mais connaître un gène ne suffit pas pour deviner l'autre :

```
quet r <- desequilibre_liaison([[30, 20], [0, 50]])
dist [r["d_prime"], r["r2"]]                     # → [1.0, 0.428571]
```

Un tableau **3 × 3** compte des personnes, par génotype : `AA`, `Aa`, `aa`
en lignes, `BB`, `Bb`, `bb` en colonnes. Une personne `AaBb` porte AB et ab,
ou bien Ab et aB : on ne le voit pas. Fari cherche les fréquences les plus
vraisemblables :

```
quet r <- desequilibre_liaison([[10, 8, 2], [12, 30, 8], [3, 9, 18]])
dist r["phase"]                                  # → estimée
dist r["haplotypes"]                             # → {AB: 33.19 %, Ab: 11.81 %, aB: 15.31 %, ab: 39.69 %}
dist [r["d_prime"], r["r2"]]                     # → [0.490375, 0.208916]
```

`khi2` vaut n · r² pour des chromosomes comptés, et deux fois le gain du
logarithme de la vraisemblance pour des génotypes ; un degré de liberté dans
les deux cas.

Sans choix particulier, D diminue à chaque génération : il est multiplié par
1 − θ. Avec un taux de 1 %, il en reste la moitié après 69 générations :

```
dist arrondir(0.25 * (1 - 0.01) ** 69, 4)        # → 0.125
```

**Limites.** Un déséquilibre ne prouve pas que deux gènes sont voisins : un
mélange récent de deux populations, ou la sélection, en créent aussi. Pour
des génotypes, on suppose que chaque gène suit la loi de Hardy et Weinberg
([`hardy_weinberg`](BIOLOGIE.md#génétique) permet de le vérifier). Avec moins
de 5 chromosomes attendus dans une case, la valeur p est peu sûre, et
`remarques` le dit.

Sources : Lewontin, 1964 ; Hill, 1974 ; Excoffier et Slatkin, 1995 ; Slatkin
et Excoffier, 1996 ; Slatkin, 2008 ; cours de Brown et de l'université du
Vermont.

## Héritabilité : les jumeaux

L'**héritabilité** h² est la part des *différences* entre les personnes
d'une population qui vient de différences entre leurs gènes. Elle change
avec la population et son milieu, et ne dit rien d'une personne.

`heritabilite_jumeaux(données)` compare la ressemblance (une corrélation)
des vrais jumeaux, dits monozygotes, et des faux, dits dizygotes.

> Formules (Falconer) : h² = 2 · (r₁ − r₂), c² = 2 · r₂ − r₁, e² = 1 − r₁
>
> r₁ : vrais jumeaux, r₂ : faux jumeaux ; c² : milieu partagé par les deux
> jumeaux ; e² : milieu propre à chacun, et erreurs de mesure
>
> Erreur type de h² : 2 · √[(1 − r₁²)²/n₁ + (1 − r₂²)²/n₂]

```
quet r <- heritabilite_jumeaux({"monozygotes": 0.8, "dizygotes": 0.5, "paires_monozygotes": 200, "paires_dizygotes": 200})
dist r["heritabilite"]                           # → 60.00 %
dist r["intervalle_heritabilite"]                # → [36.94 %, 83.06 %]
dist r["milieu_commun"]                          # → 20.00 %
dist r["milieu_propre"]                          # → 20.00 %
```

Même avec 400 paires, l'intervalle reste large. Les deux nombres de paires
ne servent qu'à lui : sans eux, il n'est pas donné. Pour trouver r₁ et r₂
depuis les mesures, voir
[`correlation_intraclasse`](BIOSTATISTIQUE.md#corrélation-intraclasse).

Un résultat hors de 0 à 100 % n'est pas caché : il montre que le modèle ne
va pas, ou qu'il y a trop peu de paires.

```
quet r <- heritabilite_jumeaux({"monozygotes": 0.7, "dizygotes": 0.3})
dist r["milieu_commun"]                          # → -10.00 %
dist longueur(r["remarques"])                    # → 1
```

**Limites.** On suppose que les vrais et les faux jumeaux partagent autant
leur milieu, que les parents ne se sont pas choisis pour leur ressemblance,
et que les effets des gènes s'ajoutent. Les intervalles supposent des mesures
réparties selon la loi normale ; dans 40 000 tirages, ils contenaient la
vraie valeur 94 à 95 fois sur 100 avec 50 à 200 paires de chaque sorte, et 92
à 93 fois avec 20.

Sources : Falconer, repris par Arbet et al., 2017 ; Visscher et al., 2008.

## Héritabilité : parents et enfants

`heritabilite_parents(données)` : la pente de la droite qui relie la mesure
des enfants à celle des parents. Un enfant par famille, dans le même ordre ; ici,
des tailles en cm.

> Formules : h² = b (moyenne des deux parents), h² = 2 · b (un seul parent)

```
quet pere <- [178, 172, 181, 169, 175, 186, 171, 180, 174, 183]
quet mere <- [165, 160, 170, 158, 168, 172, 163, 166, 161, 164]
quet enfant <- [172, 169, 174, 164, 175, 178, 170, 169, 166, 176]
quet r <- heritabilite_parents({"pere": pere, "mere": mere, "enfant": enfant})
dist r["pente"]                                  # → 0.808917
dist r["heritabilite"]                           # → 80.89 %
dist r["intervalle"]                             # → [41.13 %, 120.7 %]
dist heritabilite_parents({"pere": pere, "enfant": enfant})["heritabilite"]   # → 127.7 %
```

Avec dix familles, l'intervalle est énorme, et un seul parent donne un
résultat impossible : `remarques` le dit. Sur les trente familles du cours de
l'université de l'Utah, Fari retrouve la pente (1,007) et la corrélation
(0,651) publiées.

**Limites.** Parents et enfants partagent aussi leur maison, leur nourriture,
leurs habitudes : la pente compte tout cela comme de l'hérédité. Quand les
hommes et les femmes n'ont pas la même moyenne, comme pour la taille, il faut
d'abord ramener les mesures à la même échelle. Une héritabilité élevée ne
veut pas dire que le milieu ne peut rien changer, et ne permet pas de
comparer deux populations.

Sources : cours de l'université de l'Utah et de l'université de la
Colombie-Britannique ; Visscher et al., 2008.

## Données de chaque fonction

| Fonction | Donnée | Ce qu'il faut écrire |
|----------|--------|----------------------|
| `score_lod` | `recombinants`, `non_recombinants` | nombres entiers d'enfants |
| | `phase` | `"connue"` (sinon) ou `"inconnue"` |
| | option `taux` | 0 à 50 % : `0.1` ou `10 %` |
| `distance_genetique` | `taux` | 0 à 50 %, ou une liste pour des morceaux voisins |
| | `centimorgans` | nombre sans unité, de 0 à 10 000, ou une liste |
| `desequilibre_liaison` | tableau 2 × 2 | nombres de chromosomes : `[[AB, Ab], [aB, ab]]` |
| | tableau 3 × 3 | nombres de personnes : `AA`, `Aa`, `aa` en lignes ; `BB`, `Bb`, `bb` en colonnes |
| `heritabilite_jumeaux` | `monozygotes`, `dizygotes` | corrélations, de −1 à 1 |
| | `paires_monozygotes`, `paires_dizygotes` | nombres entiers, 4 au moins ; les deux ou aucun |
| `heritabilite_parents` | `pere`, `mere`, `enfant` | listes de même longueur, avec la même sorte d'unité ou sans ; un seul parent suffit |
| les deux héritabilités | `niveau` | 95 % sinon |

## Sources

Lus pour vérifier les formules : les cours en ligne et Arbet et al. Les tests
de Fari recalculent leurs exemples chiffrés. Les cinq fonctions ont aussi été
comparées à un calcul indépendant, sur des données tirées au hasard. Pour les
autres articles (Morton, Kosambi, Lewontin, Hill, Excoffier et Slatkin, Slatkin
et Excoffier, Slatkin, Visscher et al.), seuls la référence et, quand il
existe, le résumé ont été vérifiés, pas le texte complet : leurs formules
viennent des cours.

**Un écart avec un cours** : pour 6 recombinants sur 30, le cours de
l'université du Wisconsin fait finir l'intervalle à 0,37 ; Fari trouve 0,38, car
le LOD n'y est qu'à 0,984 du sommet.

- N. E. Morton, *Sequential tests for the detection of linkage*, Am J Hum
  Genet, 1955, 7:277-318.
- *Statistics for Human Genetics*, université de New York, chapitre 17,
  [bio.nyu.edu](https://biostatistics-and-human-genetics.bio.nyu.edu/lod.html).
- *Molecular Biology and Genetics in Modern Medicine*, cours HST.161, MIT,
  2007, leçon 3,
  [ocw.mit.edu](https://ocw.mit.edu/courses/hst-161-molecular-biology-and-genetics-in-modern-medicine-fall-2007/1c5959ee06beec3d44a57e75b7e44708_lecture03_hand.pdf).
- E. Xing, cours 10-810, université Carnegie Mellon, leçon 22,
  [cs.cmu.edu](https://www.cs.cmu.edu/~epxing/Class/10810/lecture/lecture22.pdf).
- K. Broman, G. Churchill, B. Yandell et Z.-B. Zeng, cours de génétique
  statistique, université du Wisconsin, 2003, chapitre 2,
  [stat.wisc.edu](https://pages.stat.wisc.edu/~yandell/statgen/course/notes/course2.pdf).
- K. W. Broman, *Recombination and Linkage*, université du Wisconsin,
  [kbroman.org](https://kbroman.org/teaching_misc/Corinne/corinne_course_2008-01_handout.pdf).
- Cours sur les cartes génétiques, université de Wageningen, d'après
  P. Stam, [wur.nl](https://elearningmodules.wur.nl/pbrwa/mas_mapping/MAS_Mapping24.html).
- D. D. Kosambi, Ann Eugen, 1943, 12:172-175,
  [doi:10.1111/j.1469-1809.1943.tb02321.x](https://doi.org/10.1111/j.1469-1809.1943.tb02321.x).
- R. C. Lewontin, Genetics, 1964, 49:49-67,
  [doi:10.1093/genetics/49.1.49](https://doi.org/10.1093/genetics/49.1.49).
- W. G. Hill, Heredity, 1974, 33:229-239,
  [doi:10.1038/hdy.1974.89](https://doi.org/10.1038/hdy.1974.89).
- L. Excoffier et M. Slatkin, Mol Biol Evol, 1995, 12:921-927,
  [doi:10.1093/oxfordjournals.molbev.a040269](https://doi.org/10.1093/oxfordjournals.molbev.a040269).
- M. Slatkin et L. Excoffier, Heredity, 1996, 76:377-383,
  [doi:10.1038/hdy.1996.55](https://doi.org/10.1038/hdy.1996.55).
- M. Slatkin, Nat Rev Genet, 2008, 9:477-485,
  [doi:10.1038/nrg2361](https://doi.org/10.1038/nrg2361).
- *Computational Molecular Biology*, cours CSCI 2840, université Brown,
  2021, [cs.brown.edu](https://cs.brown.edu/courses/csci2840/spring-2021/notes/MB2013_class3.pdf).
- R. Single, cours STAT 295, université du Vermont, 2014,
  [uvm.edu](https://www.uvm.edu/~rsingle/stat295/F14/notes/ClassNotes8_LD-4up.pdf).
- J. Arbet, S. Basu et M. McGue, 2017,
  [arXiv:1710.09326](https://arxiv.org/abs/1710.09326) (formules de
  Falconer et leurs erreurs types).
- P. M. Visscher, W. G. Hill et N. R. Wray, Nat Rev Genet, 2008, 9:255-266,
  [doi:10.1038/nrg2322](https://doi.org/10.1038/nrg2322).
- A. Rogers, cours Biol 5221, université de l'Utah,
  [content.csbs.utah.edu](https://content.csbs.utah.edu/~rogers/tch/ant5221/lecture/QTs2a.pdf).
- M. Whitlock, cours Bio 434, université de la Colombie-Britannique,
  [zoology.ubc.ca](https://www.zoology.ubc.ca/~whitlock/bio434/overheads/09_Quantitative_genetics.pdf).
