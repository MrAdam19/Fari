# Astronomie en Fari

Fari calcule le ciel : **positions** du Soleil, de la Lune, des planètes,
de Pluton, des comètes et des astéroïdes (à la seconde d'arc près), des
étoiles et des objets de Messier ; **levers, passages et couchers**,
crépuscules, durée du jour ; **saisons**, **phases de la Lune**,
**éclipses** (dates, sortes, grandeurs, circonstances locales), un
**almanach** de l'année (oppositions, conjonctions, élongations, périgées) ;
les **coordonnées** (équatoriales, horizontales, écliptiques, galactiques,
précession, réfraction) ; une **carte du ciel** ; et l'**astrophysique**
(magnitudes, distances, luminosité des étoiles, trous noirs, orbites,
transferts de Hohmann, décalage vers le rouge, cosmologie).

Il connaît 88 constellations, 2 896 étoiles (toutes celles visibles à
l'œil nu), les 110 objets de Messier, 148 villes et leurs fuseaux horaires
(heure d'été comprise). Tout tient dans Fari : aucune connexion n'est
nécessaire.

Les programmes de [`exemples/astronomie/`](exemples/astronomie/) montrent
tout cela en action.

- [Premier aperçu](#premier-aperçu)
- [Dates et heures](#dates-et-heures)
- [Lieux](#lieux)
- [Angles et coordonnées](#angles-et-coordonnées)
- [Le catalogue](#le-catalogue)
- [Où est-il ?](#où-est-il-)
- [Lever, passage, coucher](#lever-passage-coucher)
- [Le Soleil et les saisons](#le-soleil-et-les-saisons)
- [La Lune](#la-lune)
- [Éclipses](#éclipses)
- [Almanach](#almanach)
- [Comètes et astéroïdes](#comètes-et-astéroïdes)
- [Carte du ciel](#carte-du-ciel)
- [Astrophysique](#astrophysique)
- [Précision et sources](#précision-et-sources)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne.

## Premier aperçu

```
dist heure_lever("Soleil", "2026-12-18", "Paris")          # → 2026-12-18 08:39
dist heure_coucher("Soleil", "2026-12-18", "Paris")        # → 2026-12-18 16:55
dist phase_lune("2026-12-18 20:00")["phase"]               # → gibbeuse croissante
dist position("Mars", "2026-12-18 22:00", "Paris")["constellation"]   # → Lion
dist saisons(2027)["solstice_juin"]                        # → 2027-06-21 14:11
dist prochaine_eclipse("2026-12-18")["sorte"]              # → de Soleil annulaire
dist etoile("Sirius")["distance"]                          # → 8.7 al
```

## Dates et heures

Une date s'écrit en texte : `"2026-08-12"`, `"2026-08-12 18:30"`,
`"2026-08-12 18:30:15"`, à la norme ISO (`"2026-08-12T16:30:00Z"`), avec
un décalage (`"2026-08-12 18:30+02:00"`) ou un fuseau (`"… UTC"`).
`"maintenant"` (ou rien du tout) donne l'instant présent,
`"aujourd'hui"` le jour présent ; le dictionnaire de `maintenant()`
convient aussi.

**Sans lieu, les heures sont en temps universel (UTC).** Avec une ville,
elles sont à l'heure de cette ville (heure d'été comprise). L'option
`"fuseau"` choisit autre chose : `"UTC"`, `"+02:00"`, `"UTC−3"`,
`"Europe/Paris"`, une ville (`"Tokyo"`) ou `"local"` (l'heure de
l'ordinateur). Les dates rendues sont des textes `"AAAA-MM-JJ HH:MM:SS"`,
à la minute pour les levers, couchers et phases.

```
dist jour_julien("2000-01-01 12:00")                       # → 2451545.0
dist jour_julien("2026-07-01 12:00", {"fuseau": "Europe/Paris"})   # → 2461222.916667
dist jour_julien("2026-07-01T10:00Z")                      # → 2461222.916667
dist date_julienne(2461223.0)                              # → 2026-07-01 12:00:00
dist date_julienne(2461223.0, {"fuseau": "Asia/Tokyo"})    # → 2026-07-01 21:00:00
dist delta_t("2026-01-01")                                 # → 69.11 s
dist delta_t("1900-01-01")                                 # → -2.83 s
dist jour_julien("2026-13-01")                             # → ✦ impossible
```

`delta_t` est l'écart entre le temps terrestre (celui des éphémérides) et
le temps universel : les tables de l'IERS jusqu'en 2026, des formules
avant et une extrapolation après.

`temps_sideral` donne le temps sidéral apparent de Greenwich, ou local
avec un lieu (option `"moyen": vrai` pour le temps sidéral moyen) :

```
dist temps_sideral("2026-12-18 00:00")                     # → 86.62553°
dist hms(temps_sideral("2026-12-18 00:00"))                # → 5h 46m 30.1s
dist hms(temps_sideral("2026-12-18 22:00", "Paris"))       # → 2h 59m 20.8s
```

## Lieux

Un lieu est une ville connue (`"Paris"`, `"Montréal"`, `"Dakar"`,
`"Tokyo"`… ; `villes()` en donne la liste), ou `lieu(latitude, longitude)`
avec les options `"altitude"`, `"fuseau"` et `"nom"`. La longitude est
comptée positivement vers l'est. Une liste `[latitude, longitude]` ou un
dictionnaire conviennent aussi.

```
dist lieu("Paris")                                         # → {nom: "Paris", latitude: 48.85341°, longitude: 2.3488°, altitude: 42 m, fuseau: "Europe/Paris"}
dist lieu("Montréal")["fuseau"]                            # → America/Toronto
dist lieu(45.5, -73.6, {"fuseau": "America/Toronto", "nom": "chalet"})["nom"]   # → chalet
dist lieu("48°51′N", "2°21′E")                             # → {latitude: 48.85°, longitude: 2.35°, altitude: 0 m, fuseau: "UTC"}
dist lieu("33°52′S", "151°12′E")["latitude"]               # → -33.86667°
dist longueur(villes())                                    # → 148
dist lieu(100, 0)                                          # → ✦ hors de
dist ephemerides("Soleil", "2026-06-21", "Atlantis")       # → ✦ inconnue
```

## Angles et coordonnées

Dans les fonctions d'astronomie, **un nombre seul est un angle en
degrés**. On peut aussi écrire `30 deg`, un texte (`"6h45m08.9s"`,
`"-16°42′58″"`, `"06:45:08.9"`) ou une valeur exacte des mathématiques
(`π/4`). Les angles rendus sont en degrés (`°`). Les ascensions droites
écrites en texte sans `°` sont lues en heures.

```
dist hms(101.287)                                          # → 6h 45m 08.9s
dist dms(-16.7161)                                         # → −16° 42′ 58″
dist dms(23.4392911, {"decimales": 2})                     # → +23° 26′ 21.45″
dist hms(angle("6h45m"), {"decimales": 3})                 # → 6h 45m 00.000s
dist angle("6h45m08.9s")                                   # → 101.2870833°
dist angle("-16°42′58″")                                   # → -16.7161111°
dist angle(π/4)                                            # → 45°
dist hms("abc")                                            # → ✦ illisible
```

Changer de repère : horizontales (azimut compté depuis le nord vers
l'est, hauteur au-dessus de l'horizon), écliptiques (de J2000, ou de la
date en option), galactiques. `precession` passe d'une époque à une
autre :

```
dist vers_horizontales("6h45m08.9s", "-16°42′58″", "2026-12-18 23:00", "Paris")   # → {azimut: 139.05551°, hauteur: 14.83557°}
dist depuis_horizontales(180, 30, "2026-12-18 23:00", "Paris")   # → {ascension_droite: 59.87783°, declinaison: -11.14659°}
dist vers_ecliptiques(90, 23.4392911)                      # → {longitude: 90°, latitude: 0°}
dist depuis_ecliptiques(90, 0)                             # → {ascension_droite: 90°, declinaison: 23.43929°}
dist vers_galactiques("17h45m40.04s", "-29°00′28.1″")      # → {longitude: 359.94425°, latitude: -0.04616°}
dist depuis_galactiques(0, 90)                             # → {ascension_droite: 192.85948°, declinaison: 27.12825°}
dist precession("2h44m11.986s", "49°13′42.48″", "J2000", 2050)   # → {ascension_droite: 41.90524°, declinaison: 49.43701°}
```

Écart entre deux astres (ou deux positions), réfraction de l'atmosphère
(qui relève les astres près de l'horizon) et masse d'air traversée :

```
dist separation_angulaire("Véga", "Altaïr", {"date": "2026-12-18"})   # → 34.19647°
dist separation_angulaire(0, 0, 90, 0)                     # → 90°
dist separation_angulaire("Lune", "Jupiter", {"date": "2026-12-18"})   # → 141.68014°
dist refraction_atmospherique(0)                           # → 28.98′
dist refraction_atmospherique(0, {"apparente": vrai})      # → 34.48′
dist refraction_atmospherique(45, {"pression": 1013 hPa, "temperature": 0 °C})   # → 1.05′
dist masse_air(90)                                         # → 1.0
dist masse_air(30)                                         # → 1.994
dist masse_air(-5)                                         # → nul
```

## Le catalogue

`astre` donne la fiche d'un astre : planète, Soleil, Lune, étoile, objet
de Messier ou constellation. `planete`, `etoile`, `messier` et
`constellation` font de même, chacun pour sa sorte.

```
dist astre("Mars")["rayon"]                                # → 3389.5 km
dist astre("Jupiter")["satellites"]                        # → 95
dist planete("Saturne")["anneaux"]                         # → vrai
dist planete("Terre")["revolution"]                        # → 1.0000174 a
dist astre("Lune")["revolution"]                           # → 27.321661 j
dist astre("Soleil")["temperature_surface"]                # → 5772 K
dist planetes()                                            # → ["Mercure", "Vénus", "Terre", "Mars", "Jupiter", "Saturne", "Uranus", "Neptune"]
dist planete("Vulcain")                                    # → ✦ pas une planète
```

Les étoiles se cherchent par leur nom français ou international, par leur
désignation de Bayer ou de Flamsteed (`"α Ori"`, `"alpha Orionis"`,
`"61 Cyg"`) ou par leur numéro du catalogue Bright Star (`"HR 7001"`) :

```
dist etoile("Bételgeuse")["designation"]                   # → α Ori
dist etoile("Betelgeuse")["nom"]                           # → Bételgeuse
dist etoile("alpha Lyrae")["nom"]                          # → Véga
dist etoile("HR 7001")["nom"]                              # → Véga
dist etoile("β Ori")["nom"]                                # → Rigel
dist etoile("Polaris")["nom"]                              # → Étoile polaire
dist etoile("Sirius")["magnitude"]                         # → -1.46
dist etoile("Sirius")["type_spectral"]                     # → A1Vm
dist etoile("Sirius")["magnitude_absolue"]                 # → 1.41
dist etoile("61 Cyg")["mouvement_propre"]                  # → [4.136 ″/a, 3.203 ″/a]
dist etoile("Krypton")                                     # → ✦ inconnue
```

`etoiles` en dresse la liste, des plus brillantes aux plus faibles
(options `"magnitude_max"`, 1.5 par défaut, `"constellation"`,
`"nommees"`) :

```
dist etoiles({"magnitude_max": 0.5})                       # → ["Sirius", "Canopus", "Arcturus", "Alpha du Centaure", "Véga", "Capella", "Rigel", "Procyon", "Achernar", "Bételgeuse"]
dist etoiles({"constellation": "Orion", "magnitude_max": 2.5})   # → ["Rigel", "Bételgeuse", "Bellatrix", "Alnilam", "Alnitak", "Saïph", "Mintaka"]
dist longueur(etoiles({"magnitude_max": 6}))               # → 2895
```

Objets de Messier et constellations :

```
dist messier(31)["nom_usuel"]                              # → Galaxie d'Andromède
dist messier("M42")["sorte"]                               # → nébuleuse
dist messier("Pléiades")["nom"]                            # → M45
dist messier("M13")["constellation"]                       # → Hercule
dist objets_messier({"sorte": "galaxie", "magnitude_max": 8})   # → ["M31", "M33", "M81", "M83", "M101", "M110"]
dist longueur(objets_messier({"sorte": "amas globulaire"}))     # → 29
dist constellation("Orion")["etoiles_brillantes"]          # → ["Rigel", "Bételgeuse", "Bellatrix", "Alnilam", "Alnitak"]
dist constellation("UMa")["latin"]                         # → Ursa Major
dist constellation("Cygni")["nom"]                         # → Cygne
dist constellation(83.82, -5.39)                           # → Orion
dist longueur(constellations())                            # → 88
```

Avec un nom d'astre seul, `constellation` dit où il se trouve en ce
moment : `constellation("Mars")`.

## Où est-il ?

`position(astre, date, lieu)` donne les coordonnées apparentes (de la
date, corrigées de la nutation et de l'aberration), la constellation,
la distance, la magnitude, l'élongation (écart au Soleil), la part
éclairée et le diamètre apparent. Avec un lieu : l'azimut, la hauteur
(réfraction comprise ; `"refraction": faux` pour la hauteur géométrique)
et si l'astre est au-dessus de l'horizon.

```
quet m <- position("Mars", "2026-12-18 00:00")
dist m["ascension_droite"]                                 # → 160.04448°
dist hms(m["ascension_droite"])                            # → 10h 40m 10.7s
dist dms(m["declinaison"])                                 # → +11° 26′ 46″
dist m["constellation"]                                    # → Lion
dist m["distance"]                                         # → 1.0297103 ua
dist m["magnitude"]                                        # → 0.16
dist m["diametre"]                                         # → 9.095″
dist m["illumination"]                                     # → 91.1 %
```

```
quet l <- position("Lune", "2026-12-18 20:00", "Paris")
dist l["distance"]                                         # → 380612 km
dist l["azimut"]                                           # → 183.244°
dist l["hauteur"]                                          # → 50.406°
dist l["visible"]                                          # → vrai
dist position("Soleil", "2026-06-21 12:00", "Paris", {"fuseau": "UTC"})["hauteur"]   # → 64.547°
dist position("Bételgeuse", "2026-12-18 21:00", "Paris")["azimut"]   # → 109.105°
dist position("M31", "2026-12-18 20:00", "Paris")["hauteur"]   # → 82.124°
dist position("Sirius", "2026-12-18")["distance"]          # → 8.7 al
dist position("Pluton", "2026-12-18")["magnitude"]         # → 14.57
dist position("Terre")                                     # → ✦ lieu d'observation
dist position("Xyz")                                       # → ✦ inconnu
```

Un objet quelconque se donne par ses coordonnées (J2000) :

```
dist position({"nom": "Sgr A*", "ascension_droite": "17h45m40s", "declinaison": "-29°00′28″"}, "2026-12-18")["constellation"]   # → Sagittaire
```

## Lever, passage, coucher

`ephemerides(astre, jour, lieu)` donne, pour le jour local, le lever, le
passage au méridien (culmination), le coucher, la hauteur au passage et
les azimuts du lever et du coucher. Les heures valent pour un horizon
dégagé au niveau de la mer, à la minute près (le Soleil se lève quand le
haut de son disque paraît, la Lune de même, réfraction comprise).

```
dist ephemerides("Soleil", "2026-12-18", "Paris")          # → {nom: "Soleil", jour: "2026-12-18", lever: "2026-12-18 08:39", passage: "2026-12-18 12:47", coucher: "2026-12-18 16:55", hauteur_passage: 17.8°, azimut_lever: 125.9°, azimut_coucher: 234.1°}
dist heure_lever("Soleil", "2026-12-18", "Montréal")       # → 2026-12-18 07:30
dist heure_coucher("Soleil", "2026-06-21", "Sydney")       # → 2026-06-21 16:54
dist heure_passage("Jupiter", "2026-12-18", "Paris")       # → 2026-12-18 05:01
dist culmination("Véga", "2026-12-18", "Paris")            # → 2026-12-18 13:40
dist ephemerides("Lune", "2026-12-18", "Paris")["lever"]   # → 2026-12-18 13:02
dist ephemerides("Lune", "2026-12-18", "Paris")["coucher"] # → 2026-12-18 01:42
```

Un astre peut ne pas se lever ou ne pas se coucher du jour (nuit et jour
polaires, étoiles circumpolaires) : le lever ou le coucher vaut alors
`nul`, et `jamais_leve` ou `toujours_leve` le dit.

```
quet tromso <- lieu(69.65, 18.96, {"fuseau": "Europe/Oslo"})
dist ephemerides("Soleil", "2026-12-18", tromso)["jamais_leve"]   # → vrai
dist ephemerides("Soleil", "2026-06-21", tromso)["toujours_leve"] # → vrai
dist ephemerides("Étoile polaire", "2026-12-18", "Paris")["toujours_leve"]   # → vrai
```

Crépuscules (civil : Soleil à 6° sous l'horizon ; nautique : 12° ;
astronomique : 18°) et durée du jour :

```
quet tromso <- lieu(69.65, 18.96, {"fuseau": "Europe/Oslo"})
dist crepuscules("2026-12-18", "Paris")["civil"]           # → {aube: "2026-12-18 08:02", crepuscule: "2026-12-18 17:32"}
dist crepuscules("2026-12-18", "Paris")["astronomique"]["crepuscule"]   # → 2026-12-18 18:51
dist duree_du_jour("2026-06-21", "Paris")                  # → 16.1815 h
dist duree_du_jour("2026-12-21", "Paris")                  # → 8.2468 h
dist duree_du_jour("2026-12-18", tromso)                   # → 0 h
```

## Le Soleil et les saisons

```
dist saisons(2026)                                         # → {equinoxe_mars: "2026-03-20 14:46", solstice_juin: "2026-06-21 08:24", equinoxe_septembre: "2026-09-23 00:05", solstice_decembre: "2026-12-21 20:50"}
dist saisons(2026, {"fuseau": "Europe/Paris"})["solstice_juin"]   # → 2026-06-21 10:24
dist equation_du_temps("2026-11-03")                       # → 16.45 min
dist equation_du_temps("2026-02-11")                       # → -14.17 min
```

L'équation du temps est l'avance du temps solaire vrai (celui des cadrans
solaires) sur le temps solaire moyen.

## La Lune

```
quet p <- phase_lune("2026-12-18 20:00")
dist p["phase"]                                            # → gibbeuse croissante
dist p["illumination"]                                     # → 66.5 %
dist p["age"]                                              # → 9.8 j
dist phase_lune("2026-12-24 01:28")["phase"]               # → pleine lune
dist prochaine_phase("pleine lune", "2026-12-18")          # → 2026-12-24 01:28
dist prochaine_phase("nouvelle lune", "2026-12-18", {"fuseau": "Europe/Paris"})   # → 2027-01-07 21:24
dist phases_lune("2027-01-01", "2027-02-01")               # → [{phase: "nouvelle lune", date: "2027-01-07 20:24"}, {phase: "premier quartier", date: "2027-01-15 20:35"}, {phase: "pleine lune", date: "2027-01-22 12:17"}, {phase: "dernier quartier", date: "2027-01-29 10:55"}]
dist longueur(phases_lune(2027))                           # → 49
dist prochaine_phase("lune bleue")                         # → ✦ inconnue
```

Les phases nommées (nouvelle lune, premier quartier, pleine lune, dernier
quartier) valent une demi-journée de part et d'autre de l'instant exact ;
entre elles, la Lune est un croissant ou gibbeuse.

## Éclipses

`eclipses(année)` ou `eclipses(début, fin)` les énumère (option
`"sorte"` : `"solaire"` ou `"lunaire"`), avec l'instant du maximum, la
grandeur, le paramètre gamma (distance de l'axe de l'ombre au centre de
la Terre, en rayons terrestres) et, pour la Lune, les durées et les
contacts :

```
quet e <- eclipses(2026)
dist longueur(e)                                           # → 4
dist e[1]                                                  # → {sorte: "de Soleil annulaire", maximum: "2026-02-17 12:12:01", grandeur: 0.964, gamma: -0.9743}
dist e[3]                                                  # → {sorte: "de Soleil totale", maximum: "2026-08-12 17:45:46", grandeur: 1.039, gamma: 0.8978}
dist e[2]["totalite"]                                      # → ["2026-03-03 11:05", "2026-03-03 12:03"]
dist eclipses(2027, {"sorte": "lunaire"})[1]["sorte"]      # → de Lune pénombrale
dist prochaine_eclipse("2026-12-18", {"sorte": "solaire"})["maximum"]   # → 2027-02-06 15:59:37
```

`eclipse_locale(jour, lieu)` donne les circonstances vues d'un lieu :
début, maximum, fin, grandeur, part du Soleil cachée, hauteur du Soleil,
durée de la totalité ou de l'anneau :

```
quet ici <- eclipse_locale("2026-08-12", "Paris")
dist ici["sorte"]                                          # → partielle
dist ici["maximum"]                                        # → 2026-08-12 20:17
dist ici["obscuration"]                                    # → 92.2 %
dist ici["hauteur_soleil"]                                 # → 7.6°
quet oviedo <- eclipse_locale("2026-08-12", lieu(43.36, -5.85, {"fuseau": "Europe/Madrid"}))
dist oviedo["sorte"]                                       # → totale
dist oviedo["duree_totalite"]                              # → 1 min 51 s
dist eclipse_locale("2026-03-03", "Montréal")["visible"]   # → vrai
dist eclipse_locale("2026-05-01", "Paris")                 # → ✦ pas d'éclipse
```

## Almanach

`almanach(année)` (ou `almanach(début, fin)`) range dans l'ordre les
événements : saisons, phases de la Lune, périgées et apogées, éclipses,
périhélie et aphélie de la Terre, conjonctions et plus grandes
élongations de Mercure et de Vénus, oppositions et conjonctions des
planètes extérieures (option `"lune": faux` pour alléger).

```
quet a <- almanach(2027, {"lune": faux})
dist a[1]                                                  # → {date: "2027-01-01 17:08", evenement: "Mercure en conjonction supérieure"}
dist longueur(a)                                           # → 35
por cadhuna x in a
    si x["evenement"].contient("opposition")
        dist x["date"] + " : " + x["evenement"]
    ci fine
ci fine
```

## Comètes et astéroïdes

Un corps du système solaire se donne par ses éléments d'orbite : `q`
(distance au périhélie, en ua) ou `a` (demi-grand axe), `e`
(excentricité), `i` (inclinaison), `noeud` (longitude du nœud
ascendant), `perihelie` (argument du périhélie), en degrés, de
l'équinoxe J2000 ; et `t` (passage au périhélie), ou `m` (anomalie
moyenne) à l'`epoque` donnée. `h` et `g` (astéroïdes) ou `m1` et `k1`
(comètes) donnent la magnitude. Les orbites elliptiques, paraboliques et
hyperboliques sont permises. Les dates peuvent être des jours juliens.
Le JPL publie les éléments de tous les petits corps connus
(Small-Body Database) ; ceux-ci en viennent. Plus les éléments sont
anciens, moins la position est juste (perturbations des planètes) : pour
Cérès, des éléments de six mois donnent la position à 10″ près.

```
quet ceres <- {"nom": "Cérès", "a": 2.765552595, "e": 0.079692295, "i": 10.588027802, "noeud": 80.248626820, "perihelie": 73.294214530, "m": 274.419346376, "epoque": 2461200.5, "h": 3.34, "g": 0.12}
dist astre(ceres)["periode"]                               # → 4.5991 a
dist position(ceres, "2026-12-18")["constellation"]        # → Gémeaux
dist position(ceres, "2026-12-18")["distance"]             # → 1.6985306 ua
quet halley <- {"nom": "Halley", "q": 0.574863831, "e": 0.967935996, "i": 162.190530044, "noeud": 59.098947206, "perihelie": 112.241431464, "t": 2446469.973616, "m1": 5.5, "k1": 8}
dist astre(halley)["periode"]                              # → 75.9138 a
dist position(halley, "1986-04-10")["magnitude"]           # → 4.62
```

## Carte du ciel

`carte_du_ciel(date, lieu)` dessine le ciel visible (image SVG) : tout le
ciel au-dessus de l'horizon, le zénith au centre, le nord en haut et l'est
à gauche, comme une carte qu'on lève au-dessus de sa tête. Les étoiles
ont la couleur de leur type spectral et une taille selon leur éclat ; le
Soleil, la Lune et les planètes sont nommés. Options : `"fichier"`
(`"ciel.svg"` par défaut), `"magnitude_max"` (4.5), `"taille"` (800
points), `"noms"`, `"constellations"`, `"messier"`.

```
dist carte_du_ciel("2026-12-18 21:00", "Paris", {"fichier": "ciel.svg", "messier": vrai})   # → ciel.svg
```

## Astrophysique

Magnitudes et distances (une distance seule est en parsecs, une
parallaxe en secondes d'arc) :

```
dist magnitude_absolue(0.03, 7.68 pc)                      # → 0.603
dist magnitude_apparente(4.83, 1 ua)                       # → -26.742
dist distance_module(-1.46, 1.42)                          # → 2.65461 pc
dist distance_parallaxe(0.379 ″)                           # → 2.63852 pc
dist distance_parallaxe(768 mas)                           # → 1.30208 pc
dist convertir(distance_parallaxe(768 mas), "al")          # → 4.24681696297 al
dist somme_magnitudes([1.0, 1.0])                          # → 0.247
dist rapport_flux(1, 6)                                    # → 100.0
```

Étoiles : luminosité (loi de Stefan-Boltzmann), rayon, durée de vie sur
la séquence principale, zone habitable, température d'équilibre d'une
planète (albédo 0.3 par défaut) :

```
dist luminosite_etoile(695700 km, 5772 K)                  # → 3.82799×10²⁶ W
dist rayon_etoile(3.828e26 W, 5772 K)                      # → 695701 km
dist duree_vie_etoile(constante("M☉"))                     # → 1×10¹⁰ a
dist duree_vie_etoile(2 * constante("M☉"))                 # → 1.76777×10⁹ a
dist zone_habitable(constante("L☉"))                       # → {interieur: 0.9535 ua, exterieur: 1.374 ua}
dist temperature_equilibre(constante("L☉"), 1 ua)          # → 254.586 K
dist temperature_equilibre(constante("L☉"), 1 ua, {"albedo": 0})   # → 278.33 K
```

Gravitation : rayon de Schwarzschild, limite de Roche (fluide par
défaut, `"fluide": faux` pour un corps rigide), sphère de Hill, troisième
loi de Kepler, transfert de Hohmann (autour du Soleil, ou d'une autre
`"masse"`) et équation de Tsiolkovski :

```
dist rayon_schwarzschild(constante("M☉"))                  # → 2953.25 m
dist rayon_schwarzschild(constante("M⊕"))                  # → 0.00887006 m
dist limite_roche(6371 km, 5514 kg/m³, 3344 kg/m³)         # → 18365.3 km
dist sphere_hill(1 ua, constante("M⊕"), constante("M☉"))   # → 1496560 km
dist demi_grand_axe(1 a, constante("M☉"))                  # → 0.999987 ua
dist demi_grand_axe(27.32 j, constante("M⊕"))              # → 383168 km
quet h <- transfert_hohmann(1 ua, 1.524 ua)
dist h["dv_total"]                                         # → 5.59604 km/s
dist h["duree"]                                            # → 258.915 j
dist transfert_hohmann(6771 km, 42164 km, {"masse": constante("M⊕")})["dv_total"]   # → 3.85669 km/s
dist equation_fusee(4.4 km/s, 500 t, 100 t)                # → 7.08153 km/s
```

Décalage vers le rouge, loi de Hubble (H₀ = 67.4 km/s/Mpc par défaut,
option `"h0"`) et cosmologie : `cosmologie(z)` donne les distances et
les âges dans un univers de Friedmann plat (Planck 2018 : Ωm = 0.315 ;
options `"omega_m"`, `"omega_l"`, `"h0"`).

```
dist decalage_spectral(700 nm, 656.3 nm)                   # → 0.066585403
dist vitesse_radiale(0.1)                                  # → 28487.1 km/s
dist loi_hubble(100 Mpc)                                   # → 6740 km/s
dist distance_hubble(7000 km/s)                            # → 103.858 Mpc
dist distance_hubble(7000 km/s, {"h0": 73})                # → 95.8904 Mpc
quet c <- cosmologie(1)
dist c["distance_luminosite"]                              # → 6801.89 Mpc
dist c["temps_de_regard"]                                  # → 7.95×10⁹ a
dist age_univers()                                         # → 1.3791×10¹⁰ a
dist age_univers({"h0": 70, "omega_m": 0.3})               # → 1.3461×10¹⁰ a
```

## Précision et sources

Les positions sont vérifiées contre les éphémérides du JPL (Horizons),
les levers et couchers contre l'observatoire naval des États-Unis
(USNO), les éclipses contre le catalogue de la NASA :

| Calcul | Méthode | Écart constaté |
|---|---|---|
| Soleil, planètes | VSOP87 (Bretagnon et Francou), tronquée | < 2″ |
| Lune | ELP-2000/82 (Meeus, chapitre 47) | < 2″ |
| Pluton | Meeus, chapitre 37 (1885–2099) | < 2″ |
| Comètes, astéroïdes | Kepler à deux corps | selon l'âge des éléments |
| Étoiles | catalogue Bright Star, mouvement propre, précession, nutation, aberration | < 1″ |
| Levers et couchers | recherche de l'instant, réfraction 34′ | ± 1 min |
| Éclipses (2023–2030) | géométrie de Bessel simplifiée | maximum < 1 min, grandeur ± 0.006 |
| Magnitudes des planètes | Mallama et Hilton (2018) | ± 0.1 |

Données : VSOP87 (IMCCE, Bretagnon et Francou), tables de Meeus
*Astronomical Algorithms* (transcription de la bibliothèque Go
`meeus` de Sonia Keys, licence MIT), magnitudes des planètes (formules de
Mallama et Hilton, d'après Skyfield, licence MIT), catalogue Bright Star
(Yale, 5ᵉ édition révisée, via le CDS), limites des constellations
(Delporte, catalogue VI/42 du CDS), noms d'étoiles de l'Union
astronomique internationale (WGSN), objets de Messier (catalogue NGC 2000
du CDS), villes (GeoNames, CC BY 4.0), ΔT (IERS et NASA), paramètres
physiques des planètes (JPL, NASA). Les tables sont produites par
`outils/donnees_astronomie.fari`, à partir des sources que télécharge
`outils/telecharger_sources.fari`.

## Bon à savoir

- **Un nombre seul est en degrés.** Attention : collé au nombre, `°` est
  le degré des mathématiques, converti en radians ; `48.85°` y vaut
  0.8526… Écrire `48.85`, `48.85 deg` ou `"48°51′N"`.
- **Sans lieu, l'heure est universelle (UTC)** ; avec une ville, c'est
  l'heure de la ville. `{"fuseau": "local"}` donne l'heure de l'ordinateur.
- Les heures de lever et de coucher valent pour un horizon dégagé, au
  niveau de la mer, par temps moyen (la réfraction varie avec la
  météo : quelques minutes d'écart près de l'horizon sont normales).
- La hauteur renvoyée par `position` inclut la réfraction ; celle de
  `vers_horizontales` est géométrique (option `"refraction": vrai`).
- Les éphémérides valent de 1800 à 2200 au mieux ; au-delà, l'incertitude
  sur ΔT (la rotation de la Terre) domine pour les heures locales.
- Les dates sont grégoriennes après le 15 octobre 1582, juliennes
  avant ; l'an 0 existe (`"-0500-03-21"` est l'an 501 avant notre ère).
- Les dictionnaires renvoyés se lisent par clé (`p["phase"]`) ; les
  grandeurs se convertissent (`convertir(x, "km")`) et se calculent comme
  les autres.
