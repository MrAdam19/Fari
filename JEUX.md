# Jeux vidéo en Fari

Fari dessine, joue des sons, lit le clavier, la souris et les manettes, et
affiche de la 2D comme de la 3D, sans rien installer de plus que Fari. Ce
document en est la référence ; les programmes de
[`exemples/jeux/`](exemples/jeux/) montrent tout cela en action.

- [Premier jeu](#premier-jeu)
- [Cinq façons d'écrire un jeu](#cinq-façons-décrire-un-jeu)
- [Fenêtre et temps](#fenêtre-et-temps)
- [Dessin 2D](#dessin-2d)
- [Images, animations, tuiles](#images-animations-tuiles)
- [Transformations et caméra](#transformations-et-caméra)
- [Clavier et souris](#clavier-et-souris)
- [Manettes](#manettes)
- [Géométrie et collisions](#géométrie-et-collisions)
- [Monde d'objets et scènes](#monde-dobjets-et-scènes)
- [Entités, composants, systèmes](#entités-composants-systèmes)
- [Son et musique](#son-et-musique)
- [3D](#3d)
- [Interface : boutons, cases, curseurs](#interface--boutons-cases-curseurs)
- [Tester sans écran](#tester-sans-écran)
- [Bon à savoir](#bon-à-savoir)

## Premier jeu

```
jeu_ouvrir("Mon jeu", 640, 360)
quet x <- 320
in quant jeu_image():
    si touche_enfoncee("gauche"): x <- x - 200 * jeu_dt()
    si touche_enfoncee("droite"): x <- x + 200 * jeu_dt()
    effacer("nuit")
    cercle(x, 180, 20, "or")
ci fine
```

`jeu_image()` affiche ce qui a été dessiné, attend l'image suivante (60 par
seconde par défaut), lit le clavier et la souris, puis rend `vrai` — ou
`faux` quand la fenêtre est fermée ou que `jeu_quitter()` a été appelé. Le
dessin se fait en **coordonnées logiques** : (0, 0) en haut à gauche,
640 × 360 ici, quelle que soit la taille réelle de la fenêtre.

## Cinq façons d'écrire un jeu

Les cinq reposent sur le même moteur et se mélangent librement.

| Style | Principe | Exemple |
|---|---|---|
| Boucle | `in quant jeu_image(): …` : tout est explicite | [`recolte.fari`](exemples/jeux/recolte.fari), [`piano.fari`](exemples/jeux/piano.fari) |
| Rappels | `jeu_lancer` appelle vos fonctions au bon moment | [`jongleur.fari`](exemples/jeux/jongleur.fari) |
| Objets et scènes | des archets avec `mettre_a_jour`, `dessiner`… ; menus, pause | [`esquive.fari`](exemples/jeux/esquive.fari) |
| Déclaratif | on décrit gravité, solides, groupes ; Fari fait la physique | [`sauteur.fari`](exemples/jeux/sauteur.fari) |
| ECS | entités = composants, systèmes qui les traitent | [`feu_artifice.fari`](exemples/jeux/feu_artifice.fari) |

Et aussi : [`manege3d.fari`](exemples/jeux/manege3d.fari) (3D) et
[`manette.fari`](exemples/jeux/manette.fari) (testeur de manettes).

**Rappels.** `jeu_lancer(titre, largeur, hauteur, rappels, options)` ouvre
le jeu et tourne jusqu'à la fin. `rappels` est un dict de fonctions, toutes
facultatives :

| Rappel | Appelé |
|---|---|
| `charger()` | une fois, au début |
| `mettre_a_jour(dt)` | à chaque image |
| `dessiner()` | à chaque image, après `mettre_a_jour` |
| `touche(nom)` | pour chaque touche appuyée à cette image |
| `touche_relachee(nom)` | pour chaque touche relâchée |
| `clic(bouton, x, y)` | pour chaque bouton de souris appuyé |
| `fin()` | une fois, quand le jeu se termine |

Un nom inconnu (faute de frappe) est refusé. Forme courte :
`jeu_lancer(titre, l, h, mettre_a_jour, dessiner)`. Une fonction peut
prendre moins de paramètres que ceux offerts (`savir mettre_a_jour():`
convient).

Les trois autres styles sont décrits plus bas : [monde d'objets et
scènes](#monde-dobjets-et-scènes) (objets et déclaratif) et
[ECS](#entités-composants-systèmes).

## Fenêtre et temps

| Fonction | Rôle |
|---|---|
| `jeu_ouvrir(titre, largeur=800, hauteur=600, options)` | ouvre le jeu (une seule fenêtre de jeu à la fois) |
| `jeu_image()` | termine l'image ; `faux` quand le jeu est fini |
| `jeu_quitter()` · `jeu_fermer()` | finir à la prochaine image · fermer tout de suite |
| `jeu_ouvert()` | une fenêtre de jeu est-elle ouverte ? |
| `jeu_dt()` | secondes écoulées depuis l'image précédente (0 à la première, 0,25 au plus) |
| `jeu_temps()` | secondes depuis l'ouverture |
| `jeu_image_numero()` | numéro de l'image en cours (1, 2, …) |
| `jeu_ips()` · `jeu_ips_cible(n)` | images par seconde mesurées · visées (0 = sans limite) |
| `jeu_taille()` · `jeu_largeur()` · `jeu_hauteur()` | taille logique |
| `jeu_titre(t)` · `jeu_plein_ecran(vrai)` · `jeu_fenetre_taille(l, h)` | fenêtre |
| `jeu_focus()` | la fenêtre a-t-elle le clavier ? |
| `jeu_capture(chemin)` | enregistre l'image en cours en PNG |
| `jeu_rendu()` | façon de peindre : `"carte_graphique"`, `"logiciel"` ou `"sans_fenetre"` (`nul` sans jeu ouvert) |

Options de `jeu_ouvrir` : `echelle` (`"ajuster"` par défaut : tout le jeu
visible, bandes sur les côtés ; `"pixel"` : agrandissement entier, net pour le
pixel art ; `"etirer"` ; `"aucune"` : la zone logique suit la fenêtre),
`bandes` (couleur des bandes), `ips`, `vsync`, `zoom_fenetre` (taille de
fenêtre = taille logique × zoom), `redimensionnable`, `plein_ecran`,
`rendu` (voir ci-dessous), `sans_fenetre` (voir
[Tester sans écran](#tester-sans-écran)).

### Rendu : carte graphique ou logiciel

Une fenêtre de jeu se peint de deux façons, qui donnent la même image :

- **`"carte_graphique"`** : la carte graphique dessine (wgpu : Vulkan,
  Metal, DirectX ou OpenGL) ;
- **`"logiciel"`** : Fari calcule lui-même les pixels sur le processeur et
  les donne directement à la fenêtre.

Par défaut (`"auto"`), Fari cherche la carte graphique à la première
ouverture d'un jeu : s'il n'y a qu'un rendu logiciel du système (llvmpipe,
lavapipe, SwiftShader — le cas d'un Chromebook ou d'une machine virtuelle)
ou rien du tout, il choisit `"logiciel"`, bien plus léger que de passer
par ces pilotes ; sinon `"carte_graphique"`. Si la carte graphique refuse
d'ouvrir la fenêtre, le rendu logiciel prend le relais.

On peut forcer le choix : `jeu_ouvrir("Jeu", 640, 360, {"rendu":
"logiciel"})`, ou pour le joueur, sans toucher au script,
`FARI_JEU_RENDU=logiciel` (ou `carte_graphique`, `auto`), qui l'emporte
sur le script. `jeu_rendu()` dit lequel est utilisé.

En rendu logiciel, l'option `vsync` n'a pas d'effet : la cadence vient de
`ips` (60 images par seconde par défaut). Une grande image est peinte sur
plusieurs cœurs du processeur.

## Dessin 2D

On redessine tout à chaque image, en commençant par `effacer(couleur)`.
Ce qui est dessiné en dernier passe devant.

| Fonction | |
|---|---|
| `effacer(couleur)` | remplit l'écran |
| `rectangle(x, y, l, h, couleur, arrondi=0)` | `rectangle_contour(x, y, l, h, couleur, epaisseur=1, arrondi=0)` |
| `cercle(x, y, r, couleur)` | `cercle_contour(x, y, r, couleur, epaisseur)` |
| `ellipse(x, y, rx, ry, couleur)` | `ellipse_contour(…, epaisseur)` |
| `triangle(x1, y1, x2, y2, x3, y3, couleur)` | `triangle_contour(…, epaisseur)` |
| `polygone(points, couleur)` | `polygone_contour(points, couleur, epaisseur)` ; `polyligne(points, couleur, epaisseur)` (ouverte) |
| `ligne(x1, y1, x2, y2, couleur, epaisseur=1)` | |
| `arc(x, y, r, debut, fin, couleur, epaisseur)` | angles en degrés ; `secteur(…)` : part de tarte pleine |
| `point(x, y, couleur, taille=1)` | |
| `degrade(x, y, l, h, couleur1, couleur2, "horizontal")` | vertical par défaut |
| `dessiner_texte(texte, x, y, taille=20, couleur, options)` | options : `ancre` (`"haut_gauche"`, `"centre"`, `"bas_droite"`…), `police`, `largeur_max` (retour à la ligne), `rotation` |
| `texte_mesurer(texte, taille, options)` | `[largeur, hauteur]` |

Les points s'écrivent `[x, y]` (ou `{"x": …, "y": …}`).

**Couleurs** : un nom (`"rouge"`, `"bleu_clair"`, `"gris_fonce"`, `"or"`,
`"nuit"`, `"herbe"`…), `"#rrggbb"`, `"#rrggbbaa"` ou une liste
`[r, v, b]` / `[r, v, b, a]` (0–255).
`couleur(r, v, b, a)` et `couleur("rouge")` donnent la liste ;
`couleur_tsl(teinte, saturation, luminosite)` (teinte en degrés,
saturation et luminosité en fractions 0–1 ou en pourcentages),
`couleur_melanger(a, b, t)`, `couleur_transparence(c, opacite)`. Une
opacité s'écrit en fraction (`0.5`) ou de 0 à 255 (`128`).

## Images, animations, tuiles

| Fonction | |
|---|---|
| `image_charger(chemin)` | PNG, JPEG, GIF, BMP, WebP, QOI, TGA |
| `image_creer(l, h, couleur)` · `image_depuis_pixels(l, h, pixels)` | images faites par le programme |
| `image_pixel(img, x, y)` · `image_definir_pixel(img, x, y, couleur)` · `image_remplir(img, couleur)` | pixels (origine 0, 0) |
| `image_decouper(planche, l, h)` | liste des cases l × h d'une planche de sprites |
| `image_partie(img, x, y, l, h)` | un morceau (sans copie) |
| `image_taille(img)` · `image_copier(img)` · `image_sauver(img, chemin)` · `image_liberer(img)` | |
| `image_lisse(img, faux)` | agrandissement net (pixel art) |
| `dessiner_image(img, x, y, options)` | options : `echelle`, `largeur`, `hauteur`, `rotation`, `origine` (`"centre"` ou `[ox, oy]`), `miroir_x`, `miroir_y`, `opacite`, `teinte` ; forme courte `dessiner_image(img, x, y, echelle, rotation)` |
| `animation(images, ips=10, boucle=vrai)` | une animation, utilisable partout où une image l'est |
| `animation_image(a)` · `animation_finie(a)` · `animation_relancer(a)` | |
| `dessiner_carte(tuiles, carte, x, y, options)` | carte de tuiles : lignes d'indices (1 = première tuile, 0 = vide) ou de chiffres/lettres ; seules les cases visibles sont dessinées ; options `echelle`, `taille_case` |
| `police_charger(chemin, nom)` | police TTF/OTF pour `dessiner_texte(…, {"police": nom})`, utilisable dès l'image suivante |

## Transformations et caméra

`translater(x, y)`, `tourner(degres)`, `echelle(sx, sy)` s'appliquent à
tout ce qui est dessiné ensuite ; `transformer_pousser()` /
`transformer_tirer()` sauvent et restaurent l'état ;
`transformer_reinitialiser()` repart de zéro.

`camera(x, y, zoom=1, rotation=0)` centre la vue sur le point (x, y) du
monde ; `camera_aucune()` la retire (pour un affichage fixe par-dessus) ;
`camera_position()` ; `monde_vers_ecran(x, y)` et `ecran_vers_monde(x, y)`
convertissent ; `souris_monde()` donne la souris dans le monde.

## Clavier et souris

| Fonction | |
|---|---|
| `touche_enfoncee(nom)` | tenue en ce moment |
| `touche_appuyee(nom)` · `touche_relachee(nom)` | à cette image seulement |
| `touche_repetee(nom)` | appui ou répétition automatique (menus, saisie) |
| `touche_physique(nom, "enfoncee" \| "appuyee" \| "relachee")` | par **position** sur le clavier, nommée comme en QWERTY : `touche_physique("w")` est la touche Z d'un clavier AZERTY |
| `touches_enfoncees()` · `texte_saisi()` | liste des touches tenues · texte tapé à cette image |
| `souris_x()` · `souris_y()` · `souris_position()` · `souris_monde()` | position logique |
| `souris_enfoncee(b)` · `souris_appuyee(b)` · `souris_relachee(b)` | `b` : `"gauche"` (défaut), `"droite"`, `"milieu"` |
| `souris_molette()` · `souris_deplacement()` · `souris_dans_fenetre()` | |
| `souris_visible(faux)` · `souris_capturer(vrai)` | cacher, capturer (jeux à la première personne) |

Noms de touches : lettres et chiffres (`"a"`, `"7"`), `"haut"`, `"bas"`,
`"gauche"`, `"droite"`, `"espace"`, `"entree"`, `"echap"`, `"tab"`,
`"retour"`, `"suppr"`, `"maj"`, `"ctrl"`, `"alt"`, `"f1"` … `"f12"`, `"+"`,
`"-"`… Un nom inconnu est une erreur.

## Manettes

Lues directement dans `/dev/input` (Linux), sans bibliothèque. Les boutons
sont nommés par leur **position**, quelle que soit la marque :

- `"a"` / `"sud"` / `"croix"`, `"b"` / `"est"` / `"rond"`, `"x"` /
  `"ouest"` / `"carre"`, `"y"` / `"nord"` / `"triangle"` ;
- `"lb"`, `"rb"`, `"lt"`, `"rt"`, `"select"`, `"start"`, `"guide"`,
  `"l3"`, `"r3"`, `"haut"`, `"bas"`, `"gauche"`, `"droite"` (croix).

| Fonction | |
|---|---|
| `manettes()` | numéros des manettes branchées |
| `manette_connectee(n=1)` · `manette_nom(n)` | |
| `manette_bouton(nom, n)` · `manette_appuye(nom, n)` · `manette_relache(nom, n)` · `manette_boutons(n)` | |
| `manette_stick("gauche" \| "droite", n)` | `[x, y]` entre -1 et 1, zone morte ronde |
| `manette_axe(nom, n)` | `gauche_x`, `gauche_y`, `droite_x`, `droite_y`, `gachette_gauche`, `gachette_droite` (0–1), `croix_x`, `croix_y` |
| `manette_zone_morte(z)` | 0,15 par défaut |
| `manette_vibrer(force=0.5, duree=0.2, n)` | `vrai` si la manette sait vibrer |
| `manette_diagnostic()` | pourquoi aucune manette n'est lisible (ou `nul`) |
| `manette_simuler(bouton_ou_axe, valeur, n)` | manette virtuelle (tests, démonstrations) |

Les manettes branchées en cours de jeu sont reconnues dans la seconde.
Lire `/dev/input` demande en général d'être dans le groupe `input` (ou une
session locale) ; `manette_diagnostic()` le dit quand c'est le cas.

Ailleurs que sous Linux, les manettes ne sont pas disponibles : `manettes()`
est vide, `manette_diagnostic()` le dit, et `manette_simuler` marche quand
même.

## Géométrie et collisions

Formes : rectangle `[x, y, l, h]`, cercle `{"x", "y", "r"}`, polygone
`[[x, y], …]`, ou un objet du monde (ses champs `x`, `y`, `l`, `h`, `r`).

| Fonction | |
|---|---|
| `collision(a, b)` | n'importe quelles formes |
| `separation(a, b)` | plus petit déplacement `[dx, dy]` qui sort `a` de `b` (ou `nul`) |
| `point_dans(p, forme)` | |
| `segments_croisement(a1, a2, b1, b2)` · `rayon_lancer(origine, direction, forme)` | point de croisement · distance (en longueurs de `direction`) jusqu'à la forme, ou `nul` |
| `distance(x1, y1, x2, y2)` · `angle_vers(…)` | aussi avec des points |
| `vec_ajouter`, `vec_soustraire`, `vec_multiplier`, `vec_diviser`, `vec_longueur`, `vec_normaliser`, `vec_distance`, `vec_scalaire`, `vec_vectoriel`, `vec_angle`, `vec_depuis_angle(degres, longueur)`, `vec_tourner`, `vec_interpoler`, `vec_limiter(v, max)`, `vec_reflechir`, `vec_perpendiculaire` | vecteurs `[x, y]` |
| `interpoler(a, b, t)` · `approcher(valeur, cible, pas)` · `enrouler(v, min, max)` · `radians(d)` · `degres(r)` | |
| `adoucir(courbe, t)` | courbes d'animation : `"lineaire"`, `"entree_quad"`, `"sortie_quad"`, `"entree_sortie_cubique"`, `"sortie_rebond"`, `"sortie_elastique"`… |
| `bruit(x, y)` · `bruit_fractal(x, y, octaves)` · `bruit_graine(n)` | bruit de Perlin (terrains, nuages) |

## Monde d'objets et scènes

Un **objet** est un dict ou une instance d'archet que Fari met à jour, fait
bouger, entrechoque et dessine. `objet(dict)` crée un objet dict,
`objet_ajouter(instance)` ajoute une instance ; `objet_retirer(o)`,
`objets(groupe)`, `objets_vider()`, `objet_touche(o, groupe)`.

`monde_jouer()` fait une image complète : `monde_mettre_a_jour()` (crochets,
physique, collisions, retraits) puis `monde_dessiner()`.

Champs lus s'ils existent :

| Champs | |
|---|---|
| `x`, `y`, `l`/`largeur`, `h`/`hauteur` ou `r`/`rayon` | position (coin haut-gauche ; centre pour un cercle) et taille |
| `vx`, `vy`, `ax`, `ay`, `gravite`, `amorti`, `vmax`, `rebond` | mouvement, en pixels par seconde |
| `solide` | ne bouge pas, arrête les objets mobiles |
| `traversable` | objet mobile qui passe à travers les solides |
| `image`, `couleur`, `texte`, `taille_texte`, `rotation`, `echelle`, `miroir_x`, `opacite`, `origine`, `z`, `visible` | dessin (sans méthode `dessiner`) |
| `hud` | dessiné par-dessus, hors caméra (score, vies) |
| `duree`, `mort` | disparition après n secondes ; retrait à la fin de l'image |
| `groupe` | pour `quand_collision` et `objets(groupe)` (le nom de l'archet compte aussi) |

Après la physique, Fari écrit `sur_sol`, `contre_mur` et `contre_plafond`
(présents dès l'ajout d'un objet mobile).

Crochets (méthodes d'archet, ou fonctions rangées dans le dict, qui
reçoivent alors l'objet en premier) : `demarrer()`, `mettre_a_jour(dt)`,
`dessiner()`, `en_collision(autre)`, `touche_appuyee(nom)`, `clic(bouton)`.

`quand_collision(groupe_a, groupe_b, fonction(a, b))` réagit aux contacts ;
`camera_suivre(objet, lissage)` garde un objet au centre.

**Scènes.** Une scène est un objet avec en plus `entrer()`, `sortir()` et
`dessiner_dessus()` ; chacune a son propre monde d'objets.
`scene_changer(s)` remplace la scène, `scene_empiler(s)` en pose une
par-dessus (pause, inventaire), `scene_depiler()` y revient,
`scene_courante()`, et `scene_jouer()` fait une image de la pile. Une scène
avec `transparente` à vrai laisse voir (figée) celle du dessous.

## Entités, composants, systèmes

`entite(dict)` crée une entité dont les clés sont les composants ;
`composant_ajouter(e, nom, valeur)`, `composant_retirer(e, nom)`,
`a_composant(e, nom)`, `entite_detruire(e)`, `entite_vivante(e)`,
`entites()`, `entites_vider()`.

`requete(["pos", "vit"], ["gele"])` : les entités qui ont tous les premiers
composants et aucun des seconds.

`systeme(composants, fonction, phase="maj", options)` enregistre un
système : `fonction(e, dt)` est appelée pour chaque entité concernée ;
phase `"dessin"` pour dessiner ; options `sans` (composants exclus) et
`par_lot` (la fonction reçoit d'un coup la liste des entités).
`systemes_jouer()` lance la mise à jour puis le dessin ;
`systemes_vider()`.

## Son et musique

| Fonction | |
|---|---|
| `son_charger(chemin)` | WAV, MP3, OGG Vorbis, FLAC |
| `son_jouer(son, options)` → voix | options : `volume`, `vitesse` (hauteur), `pan` (-1 à 1), `boucle`, `fondu`, `debut` |
| `son_arreter(v, fondu)` · `son_pause(v)` · `son_reprendre(v)` · `son_en_cours(v)` | `v` : une voix, un son (toutes ses voix) ou rien (tout) |
| `son_volume(v, x)` · `son_vitesse(v, x)` · `son_pan(v, x)` · `son_position(v, s)` | réglages en direct |
| `son_duree(son)` · `son_attendre(v)` · `son_liberer(son)` | |
| `musique_jouer(chemin \| son, options)` | une seule musique à la fois, lue en continu depuis le fichier ; `fondu_croise` |
| `musique_arreter(fondu)` · `musique_pause()` · `musique_reprendre()` · `musique_volume(x)` · `musique_en_cours()` | |
| `volume_general(x)` · `son_couper(vrai)` · `son_sortie()` | |

**Synthèse.** `son_synthe(effet, options)` fabrique un bruitage :
`"saut"`, `"piece"`, `"explosion"`, `"tir"`, `"degat"`, `"bonus"`,
`"clic"`, `"bip"`, `"echec"`, `"victoire"`, `"pas"`, `"rebond"`,
`"selection"`, retouchable par `onde` (`"carre"`, `"sinus"`,
`"triangle"`, `"scie"`, `"bruit"`), `frequence`, `frequence_fin`, `duree`,
`attaque`, `declin`, `volume`, `vibrato`, `arpege`, `filtre`, `graine`,
`variation`.
`son_note("la3", 0.5, "sinus")` joue une note (noms français ou anglais,
dièses `"do#4"`, ou une fréquence) ;
`son_melodie("do3 mi3 sol3:2 -", tempo, onde)` une mélodie (`:2` = deux
temps, `-` = silence). `son_depuis_echantillons(liste, taux)`,
`son_echantillons(son)` et `son_sauver(son, "x.wav")` ouvrent l'accès aux
échantillons.

Le son sort par PulseAudio ou PipeWire, sinon directement par la carte
son (ALSA, première carte libre) ; sans eux, le jeu tourne en silence.
Tout est en Rust : Fari parle lui-même au serveur de son ou au pilote de
la carte, sans libpulse ni libasound. La sortie directe (ALSA) n'existe que
sous Linux. `son_sortie()` dit quelle sortie joue (« PulseAudio »,
« ALSA hw:0,0 (…, 48000 Hz, 2 canaux, s32) » ou « silencieuse (raison) »).

## 3D

La 3D se dessine comme la 2D, dans la même boucle : les formes 3D d'une
image forment une scène, affichée sous la 2D qui suit. Repère : y vers le
haut, unités libres (1 = un mètre, par exemple).

| Fonction | |
|---|---|
| `camera3d(position, cible, options)` | options `champ` (degrés), `proche`, `loin`, `orthographique`, `taille`, `haut` ; sans argument : la caméra actuelle |
| `cube(centre, taille, couleur, options)` · `pave(centre, [l, h, p], …)` | |
| `sphere(centre, rayon, …)` · `cylindre(centre, rayon, hauteur, …)` · `cone(…)` · `tore(centre, rayon, epaisseur, …)` | |
| `plan(centre, taille, …)` · `panneau3d(image, position, taille, {vertical})` | sol ; image toujours tournée vers la caméra |
| `ligne3d(a, b, couleur)` · `grille3d(taille, pas, couleur)` · `axes3d(longueur)` | repères |
| `maillage_charger(chemin.obj)` · `maillage_creer(sommets, faces, options)` · `maillage_dessiner(m, position, options)` | modèles OBJ (avec matériaux `.mtl`) ou faits par le programme |
| `lumiere_ambiante(couleur, force)` · `lumiere_directionnelle(direction, couleur, force)` · `lumiere_point(position, couleur, force, portee)` | 8 lumières au plus ; un soleil par défaut s'il n'y en a aucune |
| `lumiere_modifier(id, {position, couleur, intensite, portee})` · `lumiere_retirer(id)` · `lumieres_vider()` | |
| `ciel(couleur)` · `brouillard(couleur, debut, fin)` · `scene3d_zone(x, y, l, h)` | |
| `monde3d_vers_ecran(p)` · `ecran_vers_rayon3d(x, y)` · `ecran_vers_sol(x, y, hauteur=0)` | viser à la souris |

Options des formes : `rotation` (`[rx, ry, rz]` en degrés, ou un nombre pour
y), `echelle`, `couleur`, `texture` (une image), `lisse`, `repetition`,
`opacite`, `sans_lumiere`, `brillance`.

L'éclairage est calculé par pixel (Blinn-Phong) par la carte graphique,
avec anticrénelage ; en rendu logiciel et sans fenêtre, le rendu logiciel
de la 3D donne la même image (anticrénelage par suréchantillonnage 2×
jusqu'à 640 × 480 pixels).

## Interface : boutons, cases, curseurs

Pour les menus et réglages d'un jeu, en mode immédiat (on appelle le widget
à chaque image, dans le dessin) :

- `ui_bouton(texte, x, y, l, h)` → `vrai` à l'image du clic ;
- `ui_case(coche, texte, x, y)` → nouvel état ;
- `ui_curseur(valeur, min, max, x, y, l=200, {pas, texte})` → nouvelle valeur ;
- `ui_style({fond, survol, appui, texte, accent, taille, arrondi})` ;
- `ui_survol()` : la souris est-elle sur un widget ?

Ils se pilotent à la souris, au clavier (Tab / Maj+Tab ou flèches pour
passer de l'un à l'autre, Entrée ou Espace pour valider, flèches pour un
curseur) et à la manette (croix, A).

## Tester sans écran

Les variables d'environnement suivantes servent aux tests et à la
vérification d'images :

| Variable | Effet |
|---|---|
| `FARI_JEU_SANS_FENETRE=1` | aucun écran : rendu logiciel identique, temps fixe (1/60 s par image, ou 1/`ips`), entrées simulées seulement |
| `FARI_JEU_IMAGES_MAX=n` | le jeu s'arrête après n images |
| `FARI_JEU_CAPTURE=x.png` | capture de l'image n° `FARI_JEU_CAPTURE_IMAGE` (par défaut la dernière avec `FARI_JEU_IMAGES_MAX`) |
| `FARI_SON=silencieux` | aucun son (ou `FARI_SON=alsa` pour passer directement par la carte son) ; `FARI_SON_ENREGISTRER=x.wav` enregistre le mélange ; `PULSE_SERVER` choisit le serveur de son (`unix:chemin`, `tcp:machine:port`) |
| `FARI_JEU_JOURNAL=1` | rendu choisi et temps passé par image (script, rendu, et en rendu logiciel : egui, pixels, présentation) sur la sortie d'erreur |
| `FARI_JEU_RENDU=logiciel` | force le rendu (`logiciel`, `carte_graphique` ou `auto`), même si le script en demande un autre |

Dans le script, `jeu_simuler_touche(nom, appuye)` et
`jeu_simuler_souris(x, y, appuye)` (ou `(x, y, "droite", appuye)`)
simulent des entrées : comme de vraies, elles comptent à l'image
suivante. `manette_simuler` crée une manette virtuelle.

```
FARI_JEU_SANS_FENETRE=1 FARI_JEU_IMAGES_MAX=120 FARI_JEU_CAPTURE=ecran.png fari exemples/jeux/recolte.fari
```

## Bon à savoir

- **Une fonction garde une copie** des nombres et textes globaux tels
  qu'ils étaient à sa définition. Pour l'état d'un jeu, un dict (partagé)
  ou `partout score` dans la fonction.
- **Chromebook (Linux de ChromeOS)** : la carte graphique n'y est pas
  accessible ; Fari y peint donc les jeux lui-même sur le processeur
  (rendu logiciel, choisi tout seul) : `sauteur.fari` tient ses 60 images
  par seconde avec environ 4 ms par image, et le manège 3D (800 × 500)
  tourne vers 14 images par seconde. Les manettes n'y
  sont pas vues par Linux (`/dev/input` absent) : `manette_diagnostic()`
  l'explique et `exemples/jeux/manette.fari` propose une manette simulée.
- Les fenêtres de jeu, de `gui_*` et les dialogues partagent une seule
  boucle d'événements : on peut ouvrir un dialogue entre deux parties.
