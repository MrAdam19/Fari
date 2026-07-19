# Fari

Fari est un langage de script interprété dont la syntaxe s'inspire du
vieux français — les Serments de Strasbourg (842 apr. J.-C.), le plus
ancien texte proto-français conservé. Implémenté en Rust.

```
quet nom <- "monde"
dist("Bonjour, " + nom + " !")

de i <- 1 jusques a 5:
    si i % 2 == 0:
        dist(i)
    ci fine
ci fine
```

## Fonctionnalités

- Langage complet : fonctions, classes/héritage, exceptions
  (`assaier`/`si damno`), compréhensions, slicing, modules (`querre`)
- ~400 fonctions natives : algorithmes, texte, maths, structures de
  données, E/S, réseau (TCP/UDP)
- **ActivityPub** — fédération sociale façon Mastodon
- **GUI** — boîtes de dialogue et fenêtres interactives (egui) pilotées
  depuis Fari
- **Agents IA** — appel simple à Claude, boucle d'outils agentique,
  agents persistants multi-agents
- **Fari-Navigator** — pilotage d'un navigateur Chromium réel (CDP), en
  pur Rust, sans Electron/Node

## Installation

Nécessite [Rust](https://rustup.rs/) (édition 2021).

```bash
git clone https://github.com/MrAdam19/fari.git
cd fari
cargo build --release
```

Le binaire est produit dans `target/release/fari`.

## Utilisation

```bash
# REPL interactif
./target/release/fari

# Exécuter un script
./target/release/fari chemin/vers/script.fari
```

## Exemples

Le dossier [`exemples/`](exemples/) contient des programmes de
démonstration (tri, héritage/polymorphisme, blockchain, etc.) — voir
[`exemples/README.md`](exemples/README.md).

## Tests

```bash
cargo test --release
```

## Documentation

- [`Fari.md`](Fari.md) — référence détaillée du langage et journal de
  développement
- [`NAVIGATOR.md`](NAVIGATOR.md) — documentation de Fari-Navigator
  (pilotage de navigateur)

## Licence

Fari est distribué sous licence [GPLv3](LICENSE).
