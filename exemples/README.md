# Exemples Fari

Programmes de démonstration du langage Fari.

| Fichier | Démontre |
|---|---|
| [`bonjour.fari`](bonjour.fari) | Premier programme : affichage, variables, condition, boucles bornée et sur liste. Point de départ recommandé. |
| [`premiers_pas.fari`](premiers_pas.fari) | Un cran au-dessus : fonction avec paramètre par défaut, dictionnaire, gestion d'erreurs (`assaier`/`si damno`/`finalement`). |
| [`blockchain.fari`](blockchain.fari) | Classes, méthodes, `sha256` natif, minage par preuve de travail, validation de chaîne et détection de falsification. |
| [`tris.fari`](tris.fari) | Quatre algorithmes de tri (à bulles, insertion, rapide, fusion) + recherche dichotomique. Récursion, slicing, échanges en place, division entière, itération de dict, ternaire. |
| [`ecran.fari`](ecran.fari) | Écran plein au clavier (`tui_*`) : liste de tâches avec cadre, sélection, case à cocher, barre de progression, champ de saisie. |
| [`heritage.fari`](heritage.fari) | Hiérarchie de formes géométriques. Surcharge avec dispatch virtuel, héritage de méthodes/constructeur, héritage multi-niveaux, `__texte__` héritée, `est_instance` / `type_de`, polymorphisme. |

## Jeux

Dans [`jeux/`](jeux/), un exemple par façon d'écrire un jeu, plus la 3D, le
son et les manettes (référence : [`JEUX.md`](../JEUX.md)).

| Fichier | Démontre |
|---|---|
| [`jeux/recolte.fari`](jeux/recolte.fari) | Style **boucle** : tout dans `in quant jeu_image()`. Déplacement clavier ou manette, guêpes qui rebondissent, musique et bruitages synthétisés, vies, record. |
| [`jeux/jongleur.fari`](jeux/jongleur.fari) | Style **rappels** (`jeu_lancer`) : ballons à relancer au clic, étincelles, son panoramique. |
| [`jeux/esquive.fari`](jeux/esquive.fari) | Style **objets et scènes** : archets avec `mettre_a_jour`/`dessiner`/`en_collision`, menu à boutons, pause transparente par-dessus la partie, écran de fin. |
| [`jeux/sauteur.fari`](jeux/sauteur.fari) | Style **déclaratif** : niveau de plateformes écrit en texte, gravité, solides, pièces, pics, limace à écraser, caméra qui suit, saut « coyote ». |
| [`jeux/feu_artifice.fari`](jeux/feu_artifice.fari) | Style **ECS** : fusées et éclats sont des entités, des systèmes les font bouger, vieillir, exploser et dessiner (dont un système « par lot »). |
| [`jeux/manege3d.fari`](jeux/manege3d.fari) | **3D** : manège animé, lumières colorées mobiles, brouillard, caméra en orbite, caisses posées à la souris sur le sol. |
| [`jeux/piano.fari`](jeux/piano.fari) | **Son** : petit synthétiseur au clavier (position physique, AZERTY ou QWERTY) et à la souris, quatre formes d'onde, enregistrement et réécoute, widgets `ui_*`. |
| [`jeux/manette.fari`](jeux/manette.fari) | **Manettes** : sticks, gâchettes, croix et boutons de quatre manettes, vibration ; manette simulée au clavier s'il n'y en a pas. |

## Maths

Dans [`maths/`](maths/) (référence : [`MATHS.md`](../MATHS.md)).

| Fichier | Démontre |
|---|---|
| [`maths/nombres.fari`](maths/nombres.fari) | Entiers sans limite, fractions, racines exactes, π à 30 chiffres, complexes, nombres premiers, chiffrement RSA. |
| [`maths/calcul.fari`](maths/calcul.fari) | Calcul formel : développer, factoriser, dériver, intégrer, limites, développements, sommes, équations, inéquations. |
| [`maths/matrices.fari`](maths/matrices.fari) | Matrices exactes : déterminant, inverse, valeurs propres, diagonalisation, systèmes, produit vectoriel, matrice symbolique, Fibonacci. |
| [`maths/probabilites.fari`](maths/probabilites.fari) | Lois exactes et continues, quantiles, tirages, intervalle de confiance, π par Monte-Carlo. |
| [`maths/courbes.fari`](maths/courbes.fari) | Courbes de fonctions, paramétrées, polaires, implicites, nuage et régression, histogramme ; fenêtre zoomable ou fichiers PNG (argument `png`). |

## Lancer un exemple

```bash
cargo run -- exemples/blockchain.fari
# ou, avec le binaire compilé :
./target/release/fari exemples/blockchain.fari
./target/release/fari exemples/jeux/sauteur.fari
```
