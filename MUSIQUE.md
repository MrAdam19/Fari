# Musique en Fari

Fari parle musique : des notes, des intervalles, des accords et des gammes
que l'on calcule ; des morceaux que l'on écrit en quelques lignes
(`"do ré mi:2 | sol:4"`) ou en appelant des fonctions ; des instruments
synthétisés, des effets, une batterie ; des partitions gravées dans une
fenêtre ou en PNG/SVG ; les fichiers MIDI, WAV, FLAC, OGG, ABC, LilyPond
et MusicXML ; et le jeu en direct : le clavier de l'ordinateur devient un
piano, un clavier MIDI se branche, le micro écoute, transcrit et accorde.

Les programmes de [`exemples/musique/`](exemples/musique/) montrent tout
cela en action.

- [Premier aperçu](#premier-aperçu)
- [Notes](#notes)
- [Intervalles](#intervalles)
- [Accords](#accords)
- [Gammes et modes](#gammes-et-modes)
- [Harmonie](#harmonie)
- [Écrire un morceau](#écrire-un-morceau)
- [Composer avec des fonctions](#composer-avec-des-fonctions)
- [Transformer un morceau](#transformer-un-morceau)
- [Analyser, harmoniser, improviser](#analyser-harmoniser-improviser)
- [Instruments et effets](#instruments-et-effets)
- [Écouter](#écouter)
- [Jouer en direct](#jouer-en-direct)
- [Partitions](#partitions)
- [Fichiers](#fichiers)
- [Analyser un son](#analyser-un-son)
- [Micro et accordeur](#micro-et-accordeur)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
dist note("la3").frequence            # → 440.0
dist note("sol3") - note("do3")       # → quinte juste
dist accord("Sol7").notes             # → [sol, si, ré, fa]
dist gamme("ré mineur").notes         # → [ré, mi, fa, sol, la, sib, do]
dist progression("ii V I", "do majeur")  # → [Rém, Sol, Do]

quet air <- morceau("tempo:92 do3 do do ré | mi:2 ré | do:1 mi ré ré | do:4 |", "piano")
dist air                              # → morceau (1 piste, 4 mesures, 10.4 s)
jouer(air)
partition(air)
enregistrer(air, "air.mid")
```

`jouer` fait entendre le morceau, `partition` ouvre sa partition dans une
fenêtre, `enregistrer` l'écrit dans un fichier.

## Notes

Une note s'écrit en français (`do ré mi fa sol la si`, avec `#` ou `b`
— ou `dièse`, `bémol`) ou en anglais (`C D E F G A B`). Le numéro
d'octave suit la convention française : **`do3` est le do central**
(`C4` en anglais), `la3` le la du diapason (440 Hz).

```
quet la <- note("la3")
dist la                               # → la3
dist la.frequence                     # → 440.0
dist la.midi                          # → 69
dist note("C4")                       # → do3
dist note("fa#2").nom                 # → fa#2
dist note("sib").octave               # → nul
dist midi("do3")                      # → 60
dist frequence("la4")                 # → 880.0
dist note(60)                         # → do3
dist note_de_frequence(330)           # → mi3+1.96c
dist note_de_frequence(445)           # → la3+19.56c
```

Une note écrite sans octave (`"sib"`) n'a pas d'octave (`nul`) : c'est
une classe de hauteur, comme dans un accord ou une gamme ; jouée, elle
sonne dans l'octave du do central. `note(60)` part d'un numéro MIDI.
`note_de_frequence` rend la note la plus proche et, si elle n'est pas
juste, son écart en cents.

Attributs d'une note : `nom`, `lettre`, `alteration` (−2 à 2), `octave`,
`midi`, `frequence`, `classe` (0 à 11), `cents`.

```
dist enharmonique("do#3", "réb3")     # → vrai
dist enharmonies("do#3")              # → [réb3, si##2]
dist transposer("fa3", "2M")          # → sol3
dist note("si3") + 1                  # → do4
```

`+ n` et `- n` sur une note montent ou descendent de `n` demi-tons ; avec
un intervalle (`+ intervalle("3m")`), l'orthographe suit l'intervalle.

## Intervalles

```
dist note("sol3") - note("do3")       # → quinte juste
dist intervalle("3m")                 # → tierce mineure
dist intervalle("do3", "mi3")         # → tierce majeure
dist intervalle("quarte augmentée").demi_tons  # → 6
dist note("do3") + intervalle("3m")   # → mib3
dist note("do3") - intervalle("2M")   # → sib2
dist intervalle("5J") + intervalle("4J")  # → octave
dist intervalle("3M") * 2             # → quinte augmentée
dist intervalle("6m").renverse        # → tierce majeure
dist intervalle("9M").simple          # → seconde majeure
dist consonance("do3", "fa#3")        # → dissonante
dist intervalles(["do3", "mi3", "sol3", "do4"])  # → [tierce majeure, tierce mineure, quarte juste]
```

Un intervalle s'écrit `2m 2M 3m 3M 4J 4A 5d 5J 6m 6M 7m 7M 8J`, au-delà
`9M`, `11J`…, ou en toutes lettres. Attributs : `nom`, `abrege`,
`demi_tons`, `numero`, `qualite`, `consonance`, `simple`, `renverse`,
`descendant`.

## Accords

Un accord se nomme par un symbole : `Do`, `Lam`, `Sol7`, `Fa#m7b5`,
`Rébmaj9`, `Do/Mi` (renversé), ou en anglais `Am7`, `Bb`, `F#dim`.

```
quet a <- accord("Sol7")
dist a                                # → Sol7
dist a.notes                          # → [sol, si, ré, fa]
dist a.nom                            # → sol septième de dominante
dist a.fondamentale                   # → sol
dist accord("Fa#m7b5").notes          # → [fa#, la, do, mi]
dist accord("do", "m7")               # → Dom7
dist renverser(accord("Do"), 1)       # → Do/Mi
dist renverser(accord("Do"), 1).basse  # → mi
dist identifier_accord(["ré3", "fa3", "la3", "do4"])  # → Rém7
dist identifier_accord("mi3 sol3 si3 ré4 fa#4")  # → Mim9
dist est_dans("si", accord("Sol7"))   # → vrai
dist accord("Do") + intervalle("2M")  # → Ré
```

`types_accords()` donne les 38 types connus (`m`, `dim`, `aug`, `sus4`,
`7`, `maj7`, `m7b5`, `dim7`, `9`, `13`, `7alt`…).

## Gammes et modes

```
quet g <- gamme("mi bémol majeur")
dist g                                # → mib majeur (mib fa sol lab sib do ré)
dist g.notes                          # → [mib, fa, sol, lab, sib, do, ré]
dist armure(g)                        # → [sib, mib, lab]
dist relative(g)                      # → do mineur (do ré mib fa sol lab sib)
dist homonyme(g)                      # → mib mineur (mib fa solb lab sib dob réb)
dist gamme("ré dorien")               # → ré dorien (ré mi fa sol la si do)
dist gamme("la pentatonique mineure").notes  # → [la, do, ré, mi, sol]
dist mode_gamme(gamme("do majeur"), 5)  # → sol mixolydien (sol la si do ré mi fa)
dist degre(g, 5)                      # → sib
dist degre_dans("sol", gamme("do majeur"))  # → 5
dist est_dans("fa#", gamme("sol majeur"))  # → vrai
dist gamme("do majeur") + intervalle("2M")  # → ré majeur (ré mi fa# sol la si do#)
```

39 gammes et modes : majeur, les mineures, les sept modes, pentatoniques,
blues, par tons, diminuées, bebop, gammes du monde (hirajoshi, persane,
hongroise…). `gammes()` les liste.

Le cycle des quintes, de 7 bémols à 7 dièses :

```
dist longueur(cycle_quintes())        # → 15
dist tranche(cycle_quintes(), 8, 10)  # → [do majeur (do ré mi fa sol la si), sol majeur (sol la si do ré mi fa#), ré majeur (ré mi fa# sol la si do#)]
```

## Harmonie

```
dist accords_de(gamme("do majeur"))   # → [Do, Rém, Mim, Fa, Sol, Lam, Sidim]
dist accords_de(gamme("la mineur"), 4)  # → [Lam7, Sim7b5, Domaj7, Rém7, Mim7, Famaj7, Sol7]
dist progression("I vi IV V", "sol majeur")  # → [Sol, Mim, Do, Ré]
dist progression("ii7 V7 Imaj7", "si bémol majeur")  # → [Dom7, Fa7, Sibmaj7]
dist progression("canon", "ré majeur")  # → [Ré, La, Sim, Fa#m, Sol, Ré, Sol, La]
dist chiffrage(accord("Sol7"), gamme("do majeur"))  # → V7
dist chiffrage(accord("Fa"), gamme("la mineur"))  # → VI
```

`progression` comprend les degrés romains (majuscule = majeur, minuscule
= mineur, `°` diminué, `7`, `maj7`, `b`/`#` devant le degré pour un
emprunt) et seize progressions nommées (`progressions()`) :

```
dist progressions()["blues"]          # → I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7
dist progressions()["andalouse"]      # → i bVII bVI V
```

## Écrire un morceau

Un morceau s'écrit en texte, mesure après mesure :

```
quet m <- morceau("tempo:96 mesure:3/4 tonalite:sol_majeur
    mf sol3:1 la si | do4:2 si:1/2 la | sol:3 |")
dist m                                # → morceau (1 piste, 3 mesures, 5.6 s)
dist m.notation
```

`notation` réécrit le morceau, durées et octaves explicites :

```text
tempo:96 mesure:3/4 tonalite:sol_majeur
mf sol3 la3 si3 | do4:b si3:c la3 | sol3:b.
```

### Notes et octaves

- `do ré mi fa sol la si`, `do# réb`, `C D E`, `F# Bb` ; `si#`, `dob`,
  `fax` (double dièse), `sibb`.
- Avec octave : `do3`, `la4`, `C4`. Sans octave, une note se place **au
  plus près de la précédente** : `do3 ré mi fa sol la si do` monte d'une
  octave. `'` force l'octave au-dessus, `,` au-dessous (`do'`, `sol,`).
- Silence : `-`, `_`, `r` ou `silence`.
- Accord : `[do mi sol]`, `do+mi+sol`, ou un symbole entre crochets
  `[Sol7]`.

### Durées

En noires, et **collantes** : une durée vaut pour les notes suivantes
jusqu'à la prochaine.

| Écriture | Durée |
| --- | --- |
| `:4` `:r` `:w` | ronde |
| `:2` `:b` `:h` | blanche |
| `:1` `:n` `:q` | noire |
| `:1/2` `:c` `:e` `:½` | croche |
| `:1/4` `:dc` `:s` | double croche |
| `:tc` `:qc` | triple, quadruple croche |
| `:n.` `:3/2` `:2.` | pointées |

```
dist morceau("do3:1 ré mi:1/2 fa sol:2").notation  # → do3 ré3 mi3:c fa3 sol3:n~ | sol3
```

Une note qui dépasse la barre de mesure est coupée et liée (`~`) par
`notation` et par les partitions.

Nolets : `3(do:c ré mi)` (trois croches dans le temps de deux),
`5:4(…)` ; groupe répété : `(do ré)*4`. Liaison : `do:2~ do:1/2` (une
seule note de deux temps et demi).

### Barres, reprises

Les barres `|` sont **vérifiées** : une mesure trop courte ou trop longue
est signalée, sauf la première, qui peut être une anacrouse.

```text
quet m <- morceau("mesure:3/4 do3:1 ré mi | fa:2 | sol:3 |")
✦ Sagrament rompu — Ligne 1 — mesure 2 (ligne 1) : 2 temps au lieu de 3 (mesure 3/4) — incomplète
```

Reprises : `|: … :|`, `:|3` (trois fois en tout), fins alternatives
`[1 … :| [2 …`.

```
dist morceau("|: do3 ré mi fa :| sol:4 |").mesures  # → 3
```

### Nuances et articulations

- Nuances : `ppp pp p mp mf f ff fff`, accents `sfz fp` ; soufflets
  `cresc` (ou `<`) et `dim` (ou `>`) jusqu'à la nuance suivante.
- Articulations collées à la note : `!` staccato, `^` accent, `=`
  tenuto, `@` point d'orgue, `~` liaison.

```
dist morceau("p do3:1 ré cresc mi fa | f sol:2^ sol:1! sol@ |").notation  # → p do3 ré3 cresc mi3 fa3 | f sol3:b^ sol3:n! sol3@
```

### Réglages

Au début (ou en cours de route) : `tempo:120` (ou `♩=120`), `mesure:6/8`
(ou simplement `6/8`), `tonalite:ré_mineur` (ou `clef_de:ré_mineur`),
`octave:4` (octave de la première note écrite sans octave),
`instrument:violon`, `titre:Mon_air` (`_` pour les espaces). Un `%` commence
un commentaire.

### Plusieurs voix

`//` sépare des voix jouées ensemble sur la même piste. Les voix suivantes
prennent la mesure de la première.

```
quet m <- morceau("mesure:3/4 ré4:1 sol3:1/2 la si do4 | ré:1 sol3 sol |
    // sol2:2 la:1 | si:3 |", "piano")
dist m.nb_notes                       # → 11
```

### Paroles

```
quet m <- morceau("do3 do do ré | mi:2 ré |")
paroles(m, "Au clair de la lu-ne, mon a-")
```

Un tiret coupe les syllabes d'un mot ; `_` laisse une note sans syllabe.
Les paroles s'affichent sous la partition et passent dans les fichiers
MIDI, MusicXML, ABC et LilyPond.

## Composer avec des fonctions

### Morceaux et pistes

```
quet melodie <- morceau("sol3:1/2 la si do4 ré:2", "flute")
quet basse <- morceau("sol1:2 ré2", {"instrument": "basse", "volume": 0.8})
quet chanson <- superposer(melodie, basse)
dist chanson                          # → morceau (2 pistes, 1 mesure, 2 s)
dist chanson.pistes                   # → ["flute", "basse"]
```

Un dictionnaire décrit plusieurs pistes d'un coup ; la clé nomme la piste,
et son instrument quand c'en est un :

```
quet m <- morceau({
    "violon": "mi4:1 ré do ré | mi mi mi:2 |",
    "violoncelle": "do2:2 sol1 | do2:4 |",
    "accords": "Do Sol | Do |"
}, {"tempo": 100, "titre": "Petit duo"})
dist m                                # → morceau « Petit duo » (3 pistes, 2 mesures, 4.8 s)
dist m.instruments                    # → [instrument « violon », instrument « violoncelle », instrument « piano »]
```

Options de piste : `instrument`, `volume` (0 à 4), `pan` (−1 gauche à 1
droite), `muette`, `effets`, `octave`, `mesure`, `force` ou `nuance`, et
`clef`, celle de la partition : `"sol"`, `"sol8"`, `"fa"`, `"fa8"`,
`"ut3"`, `"ut4"` ou `"percussion"` (sans elle, Fari choisit d'après les
notes et l'instrument ; `cle`, l'ancien nom, reste accepté).
Options de morceau : `tempo`, `mesure`, `tonalite`, `titre`,
`compositeur`.

### Accompagnement

`accords` joue une grille d'accords dans un style :

```
quet acc <- accords("Do Lam | Fa Sol7 |", {"style": "arpege", "instrument": "guitare", "tempo": 100})
dist acc                              # → morceau (1 piste, 2 mesures, 4.8 s)
dist styles_accompagnement()          # → ["plaque", "arpege", "arpege_aller_retour", "alberti", "valse", "pop", "rock", "reggae", "bossa", "ballade", "marche", "guitare"]
```

Dans une grille, `Do:2 Sol:2` donne la durée de chaque accord (sinon la
mesure est partagée également). `{"basse": vrai}` ajoute une contrebasse.

### Batterie

```
quet b <- batterie("rock", 4)
dist b                                # → morceau (1 piste, 4 mesures, 8 s)
dist styles_batterie()                # → ["rock", "pop", "ballade", "disco", "funk", "hiphop", "reggae", "bossa", "samba", "jazz", "shuffle", "valse", "marche", "techno", "metal", "latin"]
quet motif <- batterie({"gc": "x...x...", "cc": "....x...", "ch": "x.x.x.x."}, {"grille": 1/4, "mesures": 2})
quet ecrite <- batterie("gc ch cc ch | gc gc cc ch |")
quet clave <- rythme("x..x..x...x.x...", "claves")
dist percussions()["gc"]              # → grosse caisse
```

Dans un motif, `X` est un coup accentué, `x` un coup, `o` un coup léger,
`.` un silence ; chaque signe dure `grille` noires (une double croche par
défaut). `percussions()` donne les abréviations (`gc` grosse caisse, `cc`
caisse claire, `ch` charleston, `co` charleston ouvert, `cr` crash, `ri`
ride, `t1 t2 t3` toms…).

### Assembler

```
quet a <- morceau("do3 ré mi fa")
quet b <- morceau("sol:4")
dist (a + b).notation                 # → do3 ré3 mi3 fa3 | sol3:r
dist (a * 2).mesures                  # → 2
dist enchainer(a, b, a).mesures       # → 3
dist superposer(a, a + intervalle("3M")).nb_notes  # → 8
```

`+` enchaîne, `* n` répète, `superposer` joue ensemble.

### Modifier un morceau

```
quet m <- morceau()
ajouter_piste(m, "chant", "do3 ré mi:2", "voix oh")
ajouter_note(m, "sol3", 4, 2)
ajouter_note(m, accord("Do"), 0, 4, {"piste": "chant"})
ajouter_piste(m, "basse", "do1:4 sol", {"instrument": "basse"})
regler_piste(m, "basse", {"volume": 0.7, "pan": -0.3})
tempo(m, 84)
dist m                                # → morceau (2 pistes, 2 mesures, 5.7 s)
retirer_piste(m, "basse")
dist m.pistes                         # → ["chant"]
m.titre <- "Essai"
m.tempo <- 72
dist m                                # → morceau « Essai » (1 piste, 2 mesures, 5 s)
```

Attributs d'un morceau : `titre`, `compositeur`, `tempo`, `mesure`,
`tonalite`, `duree` (secondes), `longueur` (noires), `mesures`, `pistes`,
`instruments`, `nb_notes`, `ambitus`, `notes`, `anacrouse`, `effets`,
`notation`, `accords`. `titre`, `compositeur`, `tempo`, `mesure` et
`tonalite` se modifient par affectation.

## Transformer un morceau

Chaque transformation rend un nouveau morceau.

```
quet m <- morceau("do3:1 ré mi:1/2 fa sol:2")
dist transposer(m, "5J").notation     # → sol3 la3 si3:c do4 ré4:n~ | ré4
dist (m + intervalle("2M")).notation  # → ré3 mi3 fa#3:c sol3 la3:n~ | la3
dist retrograde(m).notation           # → sol3:b fa3:c mi3 ré3:n | do3
dist miroir(m).notation               # → do3 sib2 lab2:c sol2 fa2:n~ | fa2
dist etirer(m, 2).notation            # → do3:b ré3 | mi3:n fa3 sol3:b~ | sol3
dist etirer(m, 1/2).notation          # → do3:c ré3 mi3:dc fa3 sol3:n
dist extraire(morceau("do3 ré mi fa | sol:4 | la:4 |"), 2, 3).notation  # → sol3:r | la3
dist decaler(m, 1).notation           # → - do3 ré3 mi3:c fa3 | sol3:b
dist swing(morceau("do3:c ré mi fa")).notation  # → do3:2/3 ré3:1/3 mi3:2/3 fa3:1/3
dist arpeger(morceau("[do3 mi sol]:2"), "haut", 1/2).notation  # → do3:c mi3 sol3 do3
dist canon(morceau("do3 ré mi do"), 2).nb_notes  # → 8
dist nuance(m, "pp").notation         # → pp do3 ré3 mi3:c fa3 sol3:n~ | sol3
```

- `transposer(m, intervalle)` (ou `m + intervalle`).
- `miroir(m, axe)` renverse les intervalles autour d'une note (la
  première par défaut) ; `retrograde` joue à rebours.
- `etirer(m, k)` : augmentation (`2`) ou diminution (`1/2`).
- `extraire(m, de, a)` : les mesures `de` à `a`.
- `quantifier(m, grille)` aligne les notes sur une grille (en noires,
  `1/4` par défaut) ; `humaniser(m, {"temps": 0.02, "force": 0.08})` fait
  l'inverse.
- `swing(m, 2/3)` : croches inégales.
- `arpeger(m, motif, pas)` : motif `"haut"`, `"bas"`, `"haut_bas"`,
  `"alberti"` ou liste d'indices `[1, 3, 2, 3]`.
- `canon(m, décalage, voix, intervalle)` : jusqu'à 8 voix décalées, à
  l'unisson ou transposées.

## Analyser, harmoniser, improviser

```
quet m <- morceau("tempo:120 la3:1 si do4 ré | mi:2 do | la3:4 |")
quet r <- analyser_morceau(m)
dist r["tonalite"]                    # → la mineur (la si do ré mi fa sol)
dist r["ambitus"]                     # → [la3, mi4]
dist r["mesures"]                     # → 3
dist tonalite(m)                      # → la mineur (la si do ré mi fa sol)
dist ambitus(m)                       # → [la3, mi4]
dist intervalles(m)                   # → [seconde majeure, seconde mineure, seconde majeure, seconde majeure, tierce majeure descendante, tierce mineure descendante]
```

`analyser_morceau` rend aussi les tonalités probables avec leur score, le
tempo, la mesure, la durée, le nombre de notes, les pistes, les accords et
leur chiffrage.

`harmoniser` ajoute une piste d'accords sous une mélodie ;
`improviser` invente une mélodie sur une gamme ou une grille :

```
quet h <- harmoniser(morceau("do3:1 mi sol do4 | si3 ré4 sol3:2 | la3:1 do4 fa3 la | sol:2 do:2 |"))
dist h.pistes                         # → ["piano", "accords"]
dist h.accords                        # → [Do, Sol, Lam, Fa, Sol, Do]
quet impro <- improviser(gamme("ré dorien"), {"mesures": 4, "graine": 7, "rythme": "croches"})
dist impro.mesures                    # → 4
quet sur_grille <- improviser("Dm7 G7 | Cmaj7 |", {"graine": 3})
```

`graine` rend une improvisation reproductible ; `rythme` vaut `"varie"`
(par défaut), `"simple"`, `"rapide"` ou `"lent"`.

## Instruments et effets

### Instruments

Les 128 instruments General MIDI ont un nom français (`piano`, `orgue`,
`guitare`, `violon`, `flute`, `trompette`, `saxophone`, `choeur`,
`nappe`…) ; `instruments()` les liste, plus `batterie`. Chacun est
synthétisé par Fari, sans fichier extérieur.

```
dist tranche(instruments(), 1, 6)     # → ["piano", "piano brillant", "piano electroacoustique", "piano bastringue", "piano electrique", "piano electrique 2"]
dist instrument("violoncelle")        # → instrument « violoncelle »
dist instrument(40).nom               # → violon
```

`instrument(n)` prend aussi le numéro de programme General MIDI (0 à
127 : 0 piano, 40 violon, 73 flûte…).

On crée son propre synthé :

```
quet nappe <- instrument({
    "nom": "ma nappe",
    "oscillateurs": [{"onde": "scie"}, {"onde": "scie", "desaccord": 9}],
    "attaque": 0.4, "declin": 0.5, "maintien": 0.8, "relachement": 1.2,
    "filtre": 1800, "resonance": 0.3,
    "vibrato": 12,
    "effets": ["chorus", "reverb"]
})
dist nappe                            # → instrument « ma nappe »
jouer(morceau("[do3 mib sol]:4", nappe))
```

Ondes : `sinus`, `triangle`, `scie`, `carre`, `impulsion`, `bruit`.
Réglages : `attaque`, `declin`, `maintien`, `relachement` (secondes),
`unisson` (voix désaccordées), `filtre` (Hz), `type_filtre`,
`resonance`, `ouverture`, `vibrato` (cents), `tremolo`, `volume`,
`octave`, `base` (part d'un instrument existant).

Un **échantillon** (`instrument("ma_note.wav", "la3")`) ou une **banque
SoundFont** (`instrument("banque.sf2", "Piano")`, ou par numéro de
programme) donne un instrument joué à toutes les hauteurs.
`instruments("banque.sf2")` liste les sons d'une banque.

### Effets

```
dist effets_audio()                   # → ["reverb", "echo", "chorus", "flanger", "phaser", "saturation", "compresseur", "filtre", "wah", "egaliseur", "tremolo", "auto_pan", "bitcrusher", "limiteur", "gain"]
```

```
quet m <- morceau("do3 mi sol do4", "piano")
effet(m, "reverb")
effet(m, "echo", {"temps": 0.3, "retour": 0.4})
effet(m, {"nom": "filtre", "type": "passe_haut", "frequence": 400}, "piano")
dist m.effets                         # → ["reverb", "echo (temps: 0.3, retour: 0.4)"]
```

`effet(m, nom, réglages, piste)` : sans piste, l'effet s'applique au
morceau entier. Une piste en reçoit aussi par l'option `effets` :
`morceau("…", {"instrument": "guitare", "effets": ["saturation", "echo"]})`.

## Écouter

```
quet m <- morceau("tempo:120 do3 mi sol do4:2", "piano")
jouer(m)
jouer("do3 ré mi", "violon")
jouer(m, {"volume": 0.5, "depuis": 1})
quet id <- jouer(m, {"attendre": faux})
metronome(100, 2)
quet son <- son_de(m)
son_sauver(son, "arpege.wav")
```

`jouer` attend la fin du morceau, sauf avec `{"attendre": faux}`.
Options : `volume` (0 à 4), `depuis` (en secondes), `tempo`, `instrument`,
`attendre`, `normaliser` (voir « Niveau »).
`son_de` rend le son calculé (un son de Fari, comme ceux de `son_charger`),
que l'on peut sauver, analyser ou jouer avec `son_jouer`.

**Volume.** `volume_general(0.5)` règle d'un coup tout ce qui joue (0 à 4,
1 au départ) ; c'est aussi ce que règle le curseur des fenêtres du piano et
de la partition.

**Niveau.** Un instrument seul s'entend aussi bien qu'un ensemble : Fari
choisit un gain pour tout le morceau, d'après les instruments et le nombre
de notes jouées ensemble. Les nuances, le `volume` (du morceau, d'une piste,
d'un instrument) et l'effet `gain` gardent leur sens. Pour rendre des pistes
séparées à mélanger ensuite ailleurs, `{"normaliser": faux}` garde leur
niveau dans l'ensemble (`jouer`, `son_de`, `enregistrer`).

Sans carte son (ou avec `FARI_SON=silencieux`), `jouer` attend le temps
du morceau en silence.

### Accord et diapason

```
dist diapason()                       # → 440
diapason(415)
dist note("la3").frequence            # → 415.0
diapason(440)
dist temperaments()                   # → ["egal", "juste", "pythagoricien", "mesotonique", "werckmeister", "kirnberger", "vallotti", "young"]
temperament("werckmeister")
dist note("mi3").frequence            # → 330.0
temperament("egal")
```

`notation_anglaise(vrai)` fait afficher `C4`, `Am7`, `Bb major` au lieu
de `do3`, `Lam7`, `sib majeur`.

## Jouer en direct

### Instrument en direct

```
quet p <- instrument_direct("piano")
p.appuyer("do3")
p.appuyer(accord("Mi"), 0.6)
attendre(500)
p.relacher()
p.jouer("sol3", 0.3)
p.pedale(vrai)
attendre(400)
quet m <- p.enregistrement(120)
dist quantifier(m, 1)                 # → morceau (1 piste, 1 mesure, 1 s)
p.fermer()
```

Les notes jouées sont enregistrées : `enregistrement(tempo)` rend le
morceau joué, au rythme exact du jeu, et `effacer()` recommence.
`quantifier(m, 1)` range ensuite les notes sur les noires : ici `do3` et
l'accord de mi sur le premier temps, `sol3` sur le deuxième.

### Boucles

Des boucles qui tournent ensemble, toujours en mesure, que l'on remplace
pendant qu'elles jouent — comme en *live coding* :

```
tempo_boucles(112)
boucle("batterie", batterie("funk"))
boucle("basse", "do2:1/2 do do3 do2 mib:1 fa |", "basse")
attendre(2000)
boucle("basse", "do2:1/2 sib1 do2 mib fa:1 sol |", "basse")
dist boucles()                        # → ["batterie", "basse"]
arreter_boucle("basse")
arreter_boucles()
```

Une boucle remplacée change au début de sa mesure suivante.

### Le clavier de l'ordinateur

```
quet joue <- piano("piano")
```

Ouvre un piano dans une fenêtre. Deux rangées de touches jouent deux
octaves et demie, comme sur un logiciel de musique : `Z S X D C V G B…`
(rangée du bas, avec les noires au-dessus) et `Q 2 W 3 E R 5 T…`
(rangée du haut). La disposition (QWERTY, AZERTY, QWERTZ) se reconnaît à
la première lettre jouée. La souris joue aussi.

- Flèches gauche/droite : octave ; haut/bas : force.
- Curseur en haut à droite, ou molette : volume.
- Espace : pédale. Entrée : efface l'enregistrement.
- Échap : ferme et rend le morceau joué (ou `nul`).

Options : `octave` (la plus grave affichée, 2 par défaut : do2),
`volume`, `force`, `tempo` (de l'enregistrement), `disposition`
(`"azerty"`…, sinon devinée), `midi` (`vrai` : joue aussi depuis un
clavier MIDI branché).

### Clavier MIDI

```
dist midi_entrees()                   # → []
quet joue <- clavier_midi("piano", {"duree": 1})
dist joue.nb_notes                    # → 2
```

`clavier_midi(instrument)` joue un clavier MIDI USB branché (pédale
comprise) jusqu'à Ctrl+C et rend le morceau joué. `midi_ecouter(f)`
appelle `f` à chaque message (`type`, `note`, `midi`, `force`, `canal`,
`numero`, `valeur`, `temps`) :

```
savir voir(ev):
    dist ev["type"] + " " + texte(ev["midi"])
ci fine
midi_ecouter(voir, {"duree": 1})
```

## Partitions

```
quet m <- morceau("titre:Menuet tempo:120 mesure:3/4 tonalite:sol_majeur
    ré4:1 sol3:1/2 la si do4 | ré:1 sol3 sol |", "piano")
partition(m)
enregistrer(m, "menuet.png")
enregistrer(m, "menuet.svg")
partition(m, {"fichier": "menuet_grand.png", "echelle": 2})
quet svg <- partition_svg(m)
dist commence_par(svg, "<svg")        # → vrai
```

La partition est gravée par Fari : clés (sol, fa, ut, percussions),
armure, chiffrage, ligatures, nolets, liaisons, accords, nuances et
soufflets, articulations, paroles, symboles d'accords, reprises, plusieurs
voix, piano sur deux portées, pistes de batterie. Dans la fenêtre :
molette ou flèches pour défiler, `+`/`-` (ou Ctrl+molette) pour zoomer,
Espace pour écouter en suivant un curseur, réglage du volume à la souris
en bas à droite, `S` pour enregistrer l'image, Échap pour fermer.

Options : `titre`, `compositeur`, `pistes` (noms, ou numéros à partir de 1),
`mesures` (`[5, 12]`), `largeur`, `echelle`, `espacement`, `piano`
(forcer ou refuser deux portées), `accords`, `paroles`, `nuances`,
`numeros` (de mesure), `noms` (des pistes), `anglais`, `couleur`, `fond`,
`page` (`vrai` ou `"a4"`, `"lettre"` : une image par page).

## Fichiers

```
quet m <- morceau("titre:Au_clair_de_la_lune tempo:92 do3 do do ré | mi:2 ré | do:1 mi ré ré | do:4 |", "piano")
por cadhuna ext in ["mid", "abc", "ly", "musicxml", "mxl", "txt", "wav", "flac", "ogg"]:
    enregistrer(m, "lune." + ext)
ci fine
dist charger_morceau("lune.abc").notation
dist charger_morceau("lune.musicxml").titre  # → Au clair de la lune
dist charger_morceau("lune.mid").nb_notes  # → 11
dist formats_musique()["charger"]     # → ["mid", "abc", "ly", "musicxml", "mxl", "txt", "wav/flac/ogg/mp3 (transcription d'une mélodie)"]
```

Relu depuis l'ABC :

```text
titre:Au_clair_de_la_lune tempo:92 tonalite:do_majeur
do3 do3 do3 ré3 | mi3:b ré3 | do3:n mi3 ré3 ré3 | do3:r
```

| Format | Écrire | Lire |
| --- | --- | --- |
| MIDI `.mid` | oui (pistes, tempo, paroles…) | oui |
| ABC `.abc` | oui | oui |
| LilyPond `.ly` | oui | oui |
| MusicXML `.musicxml`, `.mxl` | oui | oui |
| Notation Fari `.txt` | oui | oui |
| Partition `.png`, `.svg` | oui | — |
| Audio `.wav`, `.flac`, `.ogg` | oui (rendu du morceau) | transcription d'une mélodie |
| `.mp3` | — | transcription d'une mélodie |

Options d'écriture : `volume` (audio, 0 à 4), `bits` (WAV : 16, 24 ou 32),
`qualite` (OGG, 0 à 1), `normaliser` (audio, voir « Écouter »),
et celles des partitions pour PNG/SVG.

```
quet m <- charger_morceau("lune.mid")
enregistrer(m, "lune_douce.wav", {"volume": 0.5})
dist niveau_son("lune_douce.wav")["decibels"] < niveau_son("lune.wav")["decibels"] - 5  # → vrai
```

Le fichier ne sature pas, même avec un volume au-dessus de 1. Une option
inconnue, ou qui ne sert pas au format demandé, est une erreur — dans
`enregistrer` comme dans toutes les fonctions de musique :

```text
enregistrer(m, "lune.wav", {"volum": 0.5})
✦ Sagrament rompu — Ligne 1 — enregistrer : l'option « volum » n'existe pas — options : bits, volume, normaliser
  ↳ Vouliez-vous dire « volume » ?
```

## Analyser un son

Ces fonctions prennent un son (`son_charger`, `son_de`, `micro_enregistrer`),
un chemin de fichier audio ou un morceau (rendu d'abord).

```
quet la <- son_de(morceau("la3:4", "guitare"))
dist hauteur_son(la)                  # → la3-0.32c
dist frequence_son(la)                # → 439.92
enregistrer(morceau("tempo:100 la3:2 do4:1 mi4:1 | sol3:2 r:2 |", "guitare"), "melodie.wav")
dist attaques_son("melodie.wav")      # → [0.0, 1.2, 1.797, 2.4]
dist niveau_son("melodie.wav")["decibels"]  # → -29.2
dist spectre_son(son_de(morceau("la3:4", "flute")), 3)[1]["note"]  # → la3-2.71c
dist ecart_cents(442, "la3")          # → 7.9
dist transcrire("melodie.wav", {"tempo": 100}).notation
```

```text
tempo:100 tonalite:la_mineur
la3:b do4:n mi4 | sol3:b
```

- `hauteur_son`, `frequence_son` : la note (avec son écart en cents) et
  la fréquence d'un son tenu — pour une mélodie, de la note la plus
  présente.
- `attaques_son` : les instants (secondes) où une note commence ou un
  coup frappe — la hauteur qui change, une note rejouée, un coup de
  batterie ; le souffle ou le trémolo d'un son tenu n'en sont pas.
- `tempo_son`, `tonalite_son`, `niveau_son`, `spectre_son(son, n)` (les
  `n` pics du spectre).
- `analyser_son` rassemble tout : durée, niveau, crête, décibels, note,
  fréquence, clarté, tempo, attaques, tonalité, chromagramme.
- `transcrire(son, {"tempo": …})` fait d'une mélodie jouée ou chantée
  (une note à la fois) un morceau : hauteurs, rythme sur une grille de
  double croches, tempo deviné s'il n'est pas donné. Une corde pincée
  qu'on laisse sonner dure jusqu'à la note suivante. Deux notes
  identiques s'entendent comme deux si la seconde est rejouée (attaque,
  coup de langue, d'archet).

## Micro et accordeur

```
dist micro_info()["disponible"]       # → vrai
quet son <- micro_enregistrer(3)
dist micro_note()                     # → la3
dist micro_frequence()                # → 439.52
dist micro_niveau()["decibels"] < 0   # → vrai
```

- `micro_enregistrer(secondes, {"attendre": vrai, "silence": 2})` :
  avec `attendre`, l'enregistrement commence au premier son ; avec
  `silence`, il s'arrête après ce nombre de secondes de silence.
- `micro_note()`, `micro_frequence()`, `micro_niveau()`,
  `micro_tempo()` écoutent un court instant.
- `micro_transcrire()` : chantez ou jouez une mélodie, elle devient un
  morceau (arrêt après 2 s de silence).

```
quet chant <- micro_transcrire(10, {"tempo": 100})
dist chant.nb_notes                   # → 4
```

`micro_suivre(f, options)` appelle `f(info)` toutes les 50 ms ; `info`
contient `temps`, `niveau`, `decibels`, `son` (vrai s'il y a du son),
`attaque` (le niveau bondit : un coup, une note attaquée),
`nouvelle_note` (une note différente, ou rejouée, vient de se
stabiliser), `note`, `cents`, `frequence` et `clarte`. Le suivi s'arrête
quand `f` rend `faux`, après `duree` secondes, ou sur Ctrl+C.

```
quet entendues <- []
savir noter(info):
    si info["nouvelle_note"]:
        entendues.ajouter(info["note"])
    ci fine
ci fine
micro_suivre(noter, {"duree": 3})
dist entendues                        # → [la3, do4, mi4, sol3]
```

`accordeur()` ouvre un accordeur : la note entendue, l'écart en cents
sur une aiguille, la trace de la hauteur, la corde visée.
`accordeur("guitare")` montre les cordes à vide (aussi `basse`,
`basse5`, `ukulele`, `violon`, `alto`, `violoncelle`, `contrebasse`,
`mandoline`, `banjo`). Flèches gauche/droite : diapason ±1 Hz ; `0` :
440 Hz.

## Bon à savoir

- **Sur un Chromebook**, le micro n'est donné à Linux qu'avec le réglage
  ChromeOS qui l'y autorise ; sinon il ne capte que du silence
  (`micro_niveau()` vaut −∞ dB).
- Fari cherche le micro et la sortie son par PulseAudio, puis ALSA (Linux
  seulement).
- Variables d'environnement utiles pour essayer sans matériel :
  `FARI_SON=silencieux` (pas de son), `FARI_MICRO=fichier:chant.wav`
  (le micro « entend » un fichier, en temps réel),
  `FARI_MIDI_ENTREE=fichier:notes.bin` (messages MIDI bruts),
  `FARI_JEU_SANS_FENETRE=1` (fenêtres dessinées sans s'ouvrir).
- Une méthode est un raccourci : `m.transposer("2M")` vaut
  `transposer(m, "2M")`, `p.appuyer("do3")` vaut `direct_appuyer(p, "do3")`.
- `#` commence un commentaire en Fari : un dièse s'écrit dans un texte
  (`"do#3"`) ou par `note("do dièse 3")`.
