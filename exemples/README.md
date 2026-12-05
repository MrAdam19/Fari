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

## Lancer un exemple

```bash
cargo run -- exemples/blockchain.fari
# ou, avec le binaire compilé :
./target/release/fari exemples/blockchain.fari
```
