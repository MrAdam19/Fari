# Capteurs et appareils en Fari

Fari mesure le monde réel : il pilote une **carte Arduino** branchée en
USB (allumer une DEL, lire une tension, commander un servomoteur, parler
à un capteur I2C) sans écrire une ligne de code pour la carte, lit les
**ports série** des appareils qui envoient leurs mesures en texte
(Arduino, multimètres, modules GPS…), lit les **capteurs de l'ordinateur**
lui-même (batterie, températures, accéléromètre, lumière), et
**acquiert** des mesures au cours du temps, avec la courbe en direct,
dans un tableau de mesures prêt pour les ajustements de
[DONNEES.md](DONNEES.md).

Chaque mesure a son unité et son incertitude. Une **carte et un port
simulés** permettent d'apprendre et de vérifier un programme sans
matériel : il suffit ensuite de remplacer `carte_simulee()` par
`arduino()`.

Les programmes de [`exemples/capteurs/`](exemples/capteurs/) montrent tout
cela en action. Les grandeurs et les incertitudes sont décrites dans
[SCIENCE.md](SCIENCE.md).

- [Premier aperçu](#premier-aperçu)
- [Brancher une carte Arduino](#brancher-une-carte-arduino)
- [Les sorties](#les-sorties)
- [Les entrées](#les-entrées)
- [Le bus I2C](#le-bus-i2c)
- [La carte simulée](#la-carte-simulée)
- [Ports série](#ports-série)
- [Lire une ligne de mesures](#lire-une-ligne-de-mesures)
- [Capteurs de l'ordinateur](#capteurs-de-lordinateur)
- [Acquisition](#acquisition)
- [La courbe en direct](#la-courbe-en-direct)
- [Capteurs usuels](#capteurs-usuels)
- [Toutes les fonctions](#toutes-les-fonctions)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne. Ils utilisent
une carte simulée ; les blocs marqués `fari` demandent du matériel.

## Premier aperçu

Une DEL sur la broche 13, une tension sur l'entrée A0 :

```
quet carte <- carte_simulee()
allumer(carte, 13)
dist lire_numerique(carte, 13)           # → vrai
simuler(carte, "A0", 1.8 V)
dist lire_analogique(carte, "A0")        # → 368
dist lire_tension(carte, "A0")           # → (1.7986 ± 0.0014) V
```

La charge d'un condensateur (τ = 0,47 s), mesurée toutes les 0,1 s
pendant 3 s, puis ajustée :

```
quet carte <- carte_simulee()
simuler(carte, "A0", savir(t): 5 * (1 - exp(-t / 0.47)))
quet m <- acquerir(carte, {"broches": ["A0"], "duree": 3 s, "periode": 0.1 s, "temps": "simule"})
dist longueur(m)                         # → 31
dist m.colonnes                          # → ["t", "A0"]
quet aj <- ajuster(m, "t", "A0", "decroissance")
dist aj.tau                              # → (0.46994 ± 0.00021) s
```

Avec une vraie carte, seule la première ligne change, et la mesure prend
3 s, la courbe se traçant en direct :

```fari
quet carte <- arduino()
quet m <- acquerir(carte, {"broches": ["A0"], "duree": 3 s, "periode": 0.1 s, "tracer": vrai})
```

## Brancher une carte Arduino

Fari parle à la carte avec le protocole **Firmata** : une fois pour
toutes, téléversez sur la carte le croquis **StandardFirmata** (dans
l'IDE Arduino : menu Fichier, Exemples, Firmata, StandardFirmata).
La carte obéit ensuite à Fari, broche par broche.

```fari
dist ports_serie()        # les ports USB présents, la carte Arduino en tête
quet carte <- arduino()   # le port de la carte est trouvé tout seul
dist carte                # → carte Arduino /dev/ttyACM0 (StandardFirmata 2.5, 20 broches)
```

`arduino("/dev/ttyUSB0")` choisit le port ; les options `"vitesse"`
(57 600 bauds, celle de StandardFirmata) et `"attente"` (2 s : une carte
Uno redémarre quand le port s'ouvre) se changent au besoin.
`trouver_arduino()` donne le chemin du port de la carte, ou `nul`.

Une broche se désigne par son numéro (`13`) ou son nom (`"D13"`, `"A0"`).
`carte.broches` décrit chacune, avec les modes qu'elle accepte (comme
toute liste de Fari, elle commence à 1 : `b[15]` est la broche 14, A0) :

```
quet carte <- carte_simulee()
quet b <- carte.broches
dist longueur(b)                         # → 20
dist b[15]                               # → {broche: "A0", numero: 14, modes: ["entree", "sortie", "entree_pullup", "analogique"], mode: nul, sortie: nul}
```

## Les sorties

```
quet carte <- carte_simulee()
allumer(carte, 13)                       # niveau haut (5 V)
eteindre(carte, 13)
ecrire_numerique(carte, 12, vrai)        # vrai/faux, 1/0, "haut"/"bas"
ecrire_pwm(carte, 9, 25 %)               # rapport cyclique (0.25 ou 25 %)
ecrire_tension(carte, 10, 2 V)           # PWM de tension moyenne 2 V
servo(carte, 11, 90)                     # servomoteur à 90°
dist carte.journal["valeur"]             # → [1.0, 0.0, 1.0, 0.25, 0.4, 90.0]
```

`carte.journal` garde toutes les sorties écrites, avec l'instant (en
secondes depuis l'ouverture) : de quoi vérifier un programme. Un mode
impossible est refusé avec les modes permis :

```
quet carte <- carte_simulee()
ecrire_pwm(carte, 2, 50 %)               # → ✦ ecrire_pwm : la broche 2 n'a pas de PWM (broches PWM : 3, 5, 6, 9, 10, 11)
```

Un angle se donne en degrés (`90`, comme `servo.write` d'Arduino) ou en
angle (`90°`, `pi / 2`). `mode_broche(carte, 7, "sortie")` règle un mode
à la main ; les fonctions ci-dessus le font d'elles-mêmes.

## Les entrées

- `lire_numerique(carte, 2)` : `vrai` ou `faux` ; avec
  `{"pullup": vrai}`, la résistance de tirage interne est mise (un
  bouton entre la broche et la masse donne alors `faux` quand on appuie).
- `lire_analogique(carte, "A0")` : la valeur brute du convertisseur
  (0 à 1023 sur 10 bits).
- `lire_tension(carte, "A0")` : la tension, **avec son incertitude** :
  celle de la quantification (un pas q = 5 V/1023, d'où u = q/√12) et,
  avec `{"moyenne": 20}`, la dispersion de 20 mesures successives.

```
quet carte <- carte_simulee()
simuler(carte, "A1", 3.3 V)
dist lire_tension(carte, "A1")                       # → (3.2991 ± 0.0014) V
dist lire_tension(carte, "A1", {"moyenne": 20})      # → (3.2991 ± 0.0014) V
simuler(carte, 2, faux)
dist lire_numerique(carte, 2)                        # → faux
dist lire_numerique(carte, 3, {"pullup": vrai})      # → vrai
```

La tension de référence vaut 5 V (Uno, Nano, Mega) ; une carte à 3,3 V
se règle une fois : `tension_reference(carte, 3.3 V)` ou
`arduino({"reference": 3.3 V})`.

## Le bus I2C

Les capteurs I2C (pression, humidité, accéléromètres…) se lisent registre
par registre : `i2c_ecrire(carte, adresse, octets)` et
`i2c_lire(carte, adresse, registre, n)`. Par exemple, l'identifiant d'un
BMP280 (adresse 0x76, registre 0xD0, qui vaut 0x58) :

```fari
dist i2c_lire(carte, 0x76, 0xD0, 1)      # → [88]
```

Sur la carte simulée, `simuler_i2c(carte, adresse, f)` branche un
appareil : `f(registre, n)` rend les octets.

```
quet carte <- carte_simulee()
simuler_i2c(carte, 0x76, savir(registre, n): [0x58])
dist i2c_lire(carte, 0x76, 0xD0, 1)      # → [88]
```

## La carte simulée

`carte_simulee()` (ou `arduino("simulee")`) est un Arduino Uno : 20
broches, A0 à A5 sur 14 à 19, PWM sur 3, 5, 6, 9, 10 et 11, I2C sur A4
et A5. `simuler(carte, broche, valeur)` branche une entrée : une tension,
un niveau logique, ou une **fonction du temps** t (en secondes depuis
l'ouverture, ou temps de l'acquisition) :

```
quet carte <- carte_simulee()
simuler(carte, "A0", savir(t): 2.5 + sin(t / 600))
dist lire_tension(carte, "A0")           # → (2.5024 ± 0.0014) V
dist carte                               # → carte Arduino simulée (Uno, 20 broches)
```

Sans rien de branché, une entrée analogique lit 0 et une entrée
numérique `faux` (`vrai` avec la résistance de tirage).

## Ports série

Beaucoup d'appareils envoient leurs mesures en texte, une ligne à la fois.
Avec un croquis Arduino comme celui-ci :

```cpp
void setup() { Serial.begin(9600); }

void loop() {
  float u = analogRead(A0) * 5.0 / 1023;
  Serial.print("U=");
  Serial.print(u, 3);
  Serial.println(" V");
  delay(100);
}
```

Fari lit les lignes et leurs valeurs :

```fari
quet p <- port_serie()               # le port de la carte, à 9600 bauds
dist lire_ligne(p)                   # → U=2.481 V
dist lire_valeurs(p)                 # → {U: 2.484 V}
quet m <- acquerir(p, {"duree": 10 s, "tracer": vrai})
```

`port_serie("/dev/ttyUSB0", 115200)` choisit le port et la vitesse.
`lire_ligne(p, 2 s)` attend au plus 2 s (sinon `nul`),
`lire_lignes(p)` rend celles déjà arrivées, `ecrire(p, texte)` et
`ecrire_ligne(p, texte)` envoient des commandes, `vider(p)` jette ce qui
attend, `fermer(p)` libère le port.

Un **port simulé** envoie les lignes d'une fonction du temps, ou, sans
fonction, renvoie ce qu'on lui écrit :

```
quet p <- port_serie("simule", {"lignes": savir(t): "T=" + texte(20 + t) + " °C", "periode": 0.5 s})
dist p                                   # → port série simulé (une ligne toutes les 0.5 s)
dist lire_ligne(p)                       # → T=20.0 °C
quet b <- port_serie("simule")
ecrire_ligne(b, "LED 1")
dist lire_ligne(b)                       # → LED 1
```

## Lire une ligne de mesures

`lire_valeurs` comprend les formes courantes : nombres séparés par des
virgules, points-virgules, tabulations ou espaces, valeurs nommées
(`T=23.5`, `T:23.5` comme le traceur série d'Arduino), unités et
incertitudes. Avec des noms, le résultat est un dictionnaire ; sinon une
liste. `nan` (mesure ratée) donne `nul`.

```
dist lire_valeurs("512")                         # → [512]
dist lire_valeurs("23.5,40.1")                   # → [23.5, 40.1]
dist lire_valeurs("23,5;40,1")                   # → [23.5, 40.1]
dist lire_valeurs("T=23.5;H=40")                 # → {T: 23.5, H: 40}
dist lire_valeurs("T:23.5 H:40.1")               # → {T: 23.5, H: 40.1}
dist lire_valeurs("temp: 23.5 °C  hum: 40 %")    # → {temp: 23.5 °C, hum: 40 %}
dist lire_valeurs("g = 9.81 ± 0.02 m/s²")        # → {g: (9.81 ± 0.02) m/s²}
dist lire_valeurs("12:30:05 23.5 nan")           # → ["12:30:05", 23.5, nul]
dist lire_valeurs("1.5 2.5", {"noms": ["x", "y"]})  # → {x: 1.5, y: 2.5}
```

La virgule sépare les valeurs, sauf s'il y a des points-virgules ou des
tabulations : elle est alors décimale.

## Capteurs de l'ordinateur

`capteurs_systeme()` liste les capteurs que le système laisse lire :
batterie (niveau, tension, courant, charge), secteur, températures, et
sur les portables, tablettes et Chromebooks qui en ont, l'accéléromètre,
le gyroscope, la boussole et la lumière ambiante.
`lire_capteur(nom)` donne la valeur, avec son unité.

```fari
por cadhuna c in capteurs_systeme():
    dire "{c['nom']} : {c['valeur']}"
# batterie.niveau : 100 %
# batterie.tension : 11.997 V
dist lire_capteur("batterie.tension")    # → 11.997 V
quet m <- acquerir(["batterie.tension", "batterie.courant"], {"duree": 60 s, "periode": 1 s})
```

La liste dépend de la machine (elle peut être vide) :

```
dist type(capteurs_systeme())            # → liste
dist lire_capteur("rien")                # → ✦ lire_capteur : pas de capteur « rien » sur cet ordinateur
```

## Acquisition

`acquerir(source, options)` mesure au cours du temps et rend un
[tableau de mesures](DONNEES.md#tableaux-de-mesures) : une colonne `t`
(en s, depuis la première mesure), puis une colonne par valeur. La
source est :

- une **fonction** (avec ou sans le paramètre t, en secondes) qui rend un
  nombre, une grandeur, une liste, un dictionnaire ou une ligne de texte ;
- une **carte** (options `"broches"`, `A0` par défaut, et `"en"` :
  `"tension"` ou `"brut"`) ;
- un **port série** : chaque ligne reçue est une mesure ; une première
  ligne de textes (`temps,tension`) donne les noms des colonnes ;
- le **nom d'un capteur** de l'ordinateur, ou une liste de noms.

Elle s'arrête après `"duree"` (incluse), `"nombre"` mesures, ou quand
`"arreter_si"` (une fonction de la dernière ligne) rend vrai. Les mesures
sont prises toutes les `"periode"` (0,1 s par défaut ; ou `"frequence"`).

```
savir temperature(t):
    returnar 20 °C + 0.5 K * t
ci fine
quet m <- acquerir(temperature, {"duree": 2 s, "periode": 0.5 s, "temps": "simule"})
dist m.colonnes                          # → ["t", "temperature"]
dist m["temperature"]                    # → [20 °C, 20.25 °C, 20.5 °C, 20.75 °C, 21 °C]
```

Le **temps simulé** (`"temps": "simule"`) prend les mesures aux instants
exacts, sans attendre : pour une fonction ou un appareil simulé. Les
noms et les unités se donnent au besoin :

```
quet m <- acquerir(savir(t): [t, 2 * t], {"nombre": 3, "temps": "simule", "noms": ["x", "v"], "unites": ["m", "m/s"]})
dist m["v"]                              # → [0 m/s, 0.2 m/s, 0.4 m/s]
quet n <- acquerir(savir(t): {"h": 10 - 4.9 * t * t}, {"duree": 5 s, "periode": 0.1 s, "temps": "simule", "arreter_si": savir(l): l["h"] < 0})
dist longueur(n)                         # → 16
```

`dist m` montre le tableau :

```texte
t (s)   x (m)   v (m/s)
0       0       0
0.1     0.1     0.2
0.2     0.2     0.4
```

La mesure qui remplit la condition d'arrêt (ici, la première où h < 0)
fait partie du tableau.

Avec `"fichier": "mesures.csv"`, chaque ligne est écrite **au fur et à
mesure** (rien n'est perdu si le programme s'arrête en route), puis le
fichier est réécrit complet, incertitudes comprises, à la fin :

```
quet carte <- carte_simulee()
simuler(carte, "A0", savir(t): 1 + t)
quet m <- acquerir(carte, {"nombre": 3, "periode": 1 s, "temps": "simule", "en": "brut", "fichier": "mesures.csv"})
dist lire("mesures.csv").supprimer_espaces()   # → t (s),A0 / 0,205 / 1,409 / 2,614
```

Sans durée, ni nombre, ni condition, l'acquisition ne finirait pas :

```
dist acquerir(savir(t): t, {"periode": 1 s})   # → ✦ acquerir : donner une durée ("duree": 10 s), un nombre de mesures ("nombre": 100) ou une condition ("arreter_si")
```

Avec une carte réelle, les entrées analogiques sont **mesurées par la
carte** à la période demandée et horodatées à leur arrivée : aucune n'est
perdue, même quand Fari dessine. La liaison à 57 600 bauds transmet
environ 1 900 mesures par seconde, à partager entre les entrées : une
entrée peut être mesurée chaque milliseconde, quatre toutes les 2 à 3 ms
environ. De même, un port série est lu en parallèle.

## La courbe en direct

`"tracer": vrai` ouvre une fenêtre où la courbe se dessine pendant la
mesure, avec les dernières valeurs en titre. L'axe des temps va de 0 à la
durée prévue, ou suit les dernières secondes avec `"fenetre": 10 s`.
Quand la mesure est finie, la courbe complète reste affichée jusqu'à la
fermeture de la fenêtre (ou Échap) ; fermer la fenêtre plus tôt arrête
l'acquisition, et le tableau garde ce qui a été mesuré. La touche S
enregistre l'image.

```fari
quet m <- acquerir(carte, {"broches": ["A0", "A1"], "duree": 20 s, "periode": 20 ms, "tracer": vrai, "fenetre": 5 s})
```

`"tracer": "acquisition.png"` (ou `.svg`) écrit la courbe dans un fichier
au lieu d'ouvrir une fenêtre ; `"titre"`, `"ymin"`, `"ymax"`, `"taille"`
règlent la figure. Après l'acquisition, `enregistrer_figure` reprend la
courbe complète.

## Capteurs usuels

Les conversions des capteurs les plus courants, avec les incertitudes :

- `thermistance(R)` : température d'une thermistance CTN, modèle β
  (`{"beta": 3950 K, "r0": 10 kΩ, "t0": 25 °C}` par défaut), ou
  Steinhart-Hart (`{"a": …, "b_sh": …, "c": …}`, R en Ω) ;
- `resistance_diviseur(U)` : résistance d'un capteur (thermistance,
  photorésistance…) dans un pont diviseur, d'après la tension du point
  milieu (`{"alimentation": 5 V, "r_fixe": 10 kΩ, "capteur": "bas"}` par
  défaut ; `"haut"` si le capteur est côté alimentation) ;
- `temperature_lm35(U)` (10 mV/°C) et `temperature_tmp36(U)`
  (10 mV/°C, 0,5 V à 0 °C).

```
dist thermistance(10 kΩ)                             # → 25 °C
dist thermistance(5.0 ± 0.1 kΩ)                      # → (41.5 ± 0.5) °C
dist resistance_diviseur(2.5 ± 0.01 V)               # → (10000 ± 80) Ω
dist thermistance(resistance_diviseur(1.8 ± 0.003 V))  # → (38.536 ± 0.064) °C
dist temperature_lm35(0.235 V)                       # → 23.5 °C
dist temperature_tmp36(0.75 V)                       # → 25 °C
```

Pour un autre capteur, un étalonnage se fait avec
[`ajuster`](DONNEES.md#ajustements) : des valeurs brutes face à des
valeurs connues, puis `predire`.

## Toutes les fonctions

| Fonction | Rôle |
|---|---|
| `arduino(port, options)`, `carte_simulee()` | ouvre une carte (Firmata), réelle ou simulée |
| `allumer`, `eteindre`, `ecrire_numerique(carte, broche, v)` | sorties numériques |
| `ecrire_pwm(carte, broche, rapport)`, `ecrire_tension(carte, broche, U)` | sortie PWM |
| `servo(carte, broche, angle)` | servomoteur |
| `lire_numerique(carte, broche, options)` | entrée numérique (`"pullup"`) |
| `lire_analogique(carte, broche)`, `lire_tension(carte, broche, options)` | entrée analogique (`"moyenne"`, `"reference"`) |
| `mode_broche(carte, broche, mode)`, `intervalle_echantillonnage(carte, Δt)` | réglages |
| `tension_reference(carte, U)` | tension de référence du convertisseur |
| `i2c_ecrire(carte, adresse, octets)`, `i2c_lire(carte, adresse, registre, n)` | bus I2C |
| `simuler(carte, broche, f)`, `simuler_i2c(carte, adresse, f)` | entrées d'une carte simulée |
| `ports_serie(options)`, `trouver_arduino()` | ports présents |
| `port_serie(port, vitesse, options)` | ouvre un port série, réel ou simulé |
| `lire_ligne(p, délai)`, `lire_lignes(p)`, `lire_valeurs(p ou texte)` | lecture |
| `ecrire(p, texte)`, `ecrire_ligne(p, texte)`, `vider(p)`, `fermer(p ou carte)` | écriture, nettoyage |
| `capteurs_systeme()`, `lire_capteur(nom)` | capteurs de l'ordinateur |
| `acquerir(source, options)` | mesures au cours du temps |
| `thermistance`, `resistance_diviseur`, `temperature_lm35`, `temperature_tmp36` | capteurs usuels |

Toutes s'écrivent aussi en méthodes : `carte.allumer(13)`,
`p.lire_ligne()`. Les options d'`acquerir` : `"duree"`, `"periode"` ou
`"frequence"`, `"nombre"`, `"arreter_si"`, `"temps"`, `"broches"`, `"en"`,
`"reference"`, `"incertitude"`, `"pullup"`, `"noms"`, `"unites"`,
`"fichier"`, `"tracer"`, `"fenetre"`, `"titre"`, `"ymin"`, `"ymax"`,
`"taille"`.

## Bon à savoir

- **Sous Linux**, l'accès aux ports série demande d'être dans le groupe
  « dialout » (`sudo usermod -aG dialout $USER`, puis se reconnecter) ;
  Fari le rappelle si l'accès est refusé.
- **Sous ChromeOS**, une carte branchée doit d'abord être partagée avec
  Linux, dans les paramètres de ChromeOS (section Linux, appareils USB).
- **Ailleurs que sous Linux**, les ports série ne sont pas disponibles :
  `arduino()` et `port_serie()` donnent une erreur qui le dit,
  `ports_serie()` est vide et `trouver_arduino()` vaut `nul`. La carte et le
  port simulés ne demandent aucun matériel.
- Un port ne s'ouvre que dans **un programme à la fois** : fermer le
  moniteur série de l'IDE Arduino avant de lancer Fari.
- Une carte Uno ou Nano **redémarre** quand le port s'ouvre :
  `arduino()` attend 2 s ; pour un port série,
  `port_serie(…, {"attente": 2 s})`.
- Les incertitudes des tensions sont celles de la **quantification**
  seule : la tension de référence (l'alimentation USB, à quelques %
  près) peut ajouter une erreur commune à toutes les mesures. Mesurer
  l'alimentation au multimètre et la donner avec `tension_reference`
  l'élimine.
- Un appareil branché, débranché ou fermé donne une erreur claire
  (« port fermé (carte débranchée ?) ») plutôt qu'un programme bloqué.
- Ctrl-C interrompt une acquisition ; avec `"fichier"`, les mesures déjà
  prises sont dans le fichier.
