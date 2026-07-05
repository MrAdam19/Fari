# Fari-Navigator — pont Electron/Blink

Permet à Fari de piloter un **vrai navigateur** (moteur Blink, via Electron)
sans recompiler Blink. Un processus Electron ouvre une fenêtre Chromium et
expose un serveur **WebSocket** local ; l'interpréteur Fari (Rust) lui envoie
des commandes JSON, et Electron les exécute sur la page réelle.

```
  Fari (Rust)  ──WebSocket/JSON──►  Electron (Blink)  ──►  page web réelle
       ▲                                   │
       └────────── résultat JSON ──────────┘
```

## Installation

```bash
cd navigator
npm install          # installe ws + electron
```

> Si `npm install` ne télécharge pas le binaire Electron (message
> « Electron failed to install correctly »), le zip est en général déjà dans
> `~/.cache/electron/…` : l'extraire à la main —
> `unzip ~/.cache/electron/*/electron-*-linux-x64.zip -d node_modules/electron/dist`
> puis `printf electron > node_modules/electron/path.txt`.

## Lancement

```bash
npm start                       # fenêtre visible
FARI_NAVIGATOR_HEADLESS=1 npm start   # fenêtre masquée (rendu hors-écran)
```

Variables d'environnement :

| Variable                  | Rôle                                   | Défaut |
|---------------------------|----------------------------------------|--------|
| `FARI_NAVIGATOR_PORT`     | Port WebSocket                         | `8477` |
| `FARI_NAVIGATOR_HEADLESS` | `1` → fenêtre masquée                  | —      |

Côté Fari, l'URL du serveur est surchargeable via `FARI_NAVIGATOR_URL`
(défaut `ws://127.0.0.1:8477`).

## Verbes Fari (builtins)

| Fari                         | Action                                              | Renvoie            |
|------------------------------|-----------------------------------------------------|--------------------|
| `visita(url)`                | Navigue vers l'URL                                  | URL finale         |
| `atende(quoi[, ms])`         | `"cargament"` → fin de chargement ; sinon attend le sélecteur CSS (délai `ms`, défaut 10 000 ; lève si dépassé) | `vrai` |
| `lit(quoi)`                  | `"titre"`, `"url"`, `"texte"`, ou sélecteur CSS     | texte (ou `nul`)   |
| `clic(selecteur)`            | Clique le premier élément correspondant             | `vrai`             |
| `escriu(selecteur, texte)`   | Saisit du texte dans un champ                       | `vrai`             |
| `navigateur_fermer()`        | Ferme la connexion (sans quitter Electron)          | `nul`              |

Toute erreur (navigateur injoignable, élément introuvable…) est levée comme un
« Sagrament rompu » attrapable par `assaier / si damno`.

## Deux syntaxes

**Forme fonction** — composable, renvoie une valeur :

```fari
quet u <- visita("https://example.com")
atende("cargament")
dist("Titre : " + lit("titre"))
navigateur_fermer()
```

**Forme bareword** (façon Serments) — instruction impérative, un verbe suivi
d'arguments (chaîne guillemetée ou mot nu → chaîne) :

```fari
visita "https://example.com"
atende cargament
atende "#resultats"       # attend l'apparition d'un élément (contenu dynamique)
lit titre                 # verbe de requête : lit ET affiche « Example Domain »
clic "#lien"
escriu "#recherche" "Fari"
```

Le bareword `lit` **affiche** le résultat (verbe de requête) ; les autres verbes
agissent en silence. Pour capturer une valeur, utiliser la forme fonction
(`quet t <- lit("titre")`). Un mot-clé reste utilisable comme variable dès qu'il
est suivi d'une flèche (`lit <- 5`) ou d'un opérateur (`lit + 1`).

## Protocole (pour référence)

- Fari → Electron : `{"cmd": "<verbe>", "args": [ … ]}`
- Electron → Fari : `{"ok": true, "result": <valeur>}`
  ou `{"ok": false, "error": "<message>"}`

## État

Prototype fonctionnel : `visita`, `atende`, `lit`, `clic`, `escriu`,
`navigateur_fermer` opérationnels de bout en bout. Pistes suivantes :
sucre syntaxique bareword (`visita "url"`, `lit titre`), gestion de plusieurs
onglets/fenêtres, capture d'écran, attente d'événements réseau.
