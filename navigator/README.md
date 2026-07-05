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
| `atende(quoi)`               | `"cargament"` → fin de chargement ; sinon sélecteur | `vrai`/`faux`      |
| `lit(quoi)`                  | `"titre"`, `"url"`, `"texte"`, ou sélecteur CSS     | texte (ou `nul`)   |
| `clic(selecteur)`            | Clique le premier élément correspondant             | `vrai`             |
| `escriu(selecteur, texte)`   | Saisit du texte dans un champ                       | `vrai`             |
| `navigateur_fermer()`        | Ferme la connexion (sans quitter Electron)          | `nul`              |

Toute erreur (navigateur injoignable, élément introuvable…) est levée comme un
« Sagrament rompu » attrapable par `assaier / si damno`.

## Exemple

```fari
quet u <- visita("https://example.com")
atende("cargament")
dist("Titre : " + lit("titre"))
navigateur_fermer()
```

## Protocole (pour référence)

- Fari → Electron : `{"cmd": "<verbe>", "args": [ … ]}`
- Electron → Fari : `{"ok": true, "result": <valeur>}`
  ou `{"ok": false, "error": "<message>"}`

## État

Prototype fonctionnel : `visita`, `atende`, `lit`, `clic`, `escriu`,
`navigateur_fermer` opérationnels de bout en bout. Pistes suivantes :
sucre syntaxique bareword (`visita "url"`, `lit titre`), gestion de plusieurs
onglets/fenêtres, capture d'écran, attente d'événements réseau.
