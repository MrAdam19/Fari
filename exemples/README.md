# Exemples Fari

Programmes de démonstration du langage Fari.

| Fichier | Démontre |
|---|---|
| [`blockchain.fari`](blockchain.fari) | Classes, méthodes, `sha256` natif, minage par preuve de travail, validation de chaîne et détection de falsification. |
| [`tris.fari`](tris.fari) | Quatre algorithmes de tri (à bulles, insertion, rapide, fusion) + recherche dichotomique. Récursion, slicing, échanges en place, division entière, itération de dict, ternaire. |
| [`heritage.fari`](heritage.fari) | Hiérarchie de formes géométriques. Surcharge avec dispatch virtuel, héritage de méthodes/constructeur, héritage multi-niveaux, `__texte__` héritée, `est_instance` / `type_de`, polymorphisme. |

## Lancer un exemple

```bash
cargo run -- exemples/blockchain.fari
# ou, avec le binaire compilé :
./target/release/fari exemples/blockchain.fari
```
