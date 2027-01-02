# Chiffrement

Protéger un texte ou un fichier par une clef ou un mot de passe (AES-256-GCM),
et garder les mots de passe d'un programme (Argon2id), avec des méthodes et des
bibliothèques connues. Référence générale du langage : [`Fari.md`](Fari.md).

> **⚠ Cette page décrit la 2.35.0. De la 2.24.0 à la 2.34.0, `chiffrer_aes`
> n'était pas du chiffrement**, mais un simple « ou exclusif » (XOR) avec la
> clef. Ce que ces versions ont chiffré n'est pas protégé, même après la mise à
> jour : lisez
> [« Données de la 2.34.0 ou d'avant »](#données-de-la-2340-ou-davant).
>
> **⚠ Ces versions se trompaient aussi sur les octets** : un mot de passe en
> octets laissait entrer n'importe quel autre de même longueur, et deux fichiers
> différents de même taille avaient la même empreinte `sha256` ou `md5` et la
> même signature `hmac_signer`. Ces empreintes et ces signatures sont à refaire :
> [mots de passe](#empreintes-faites-doctets),
> [fichiers](#empreintes-et-signatures).
>
> **⚠ `hacher_mdp(mdp, sel)`, avec un sel choisi, ne convient pas pour garder
> des mots de passe**, dans aucune version, 2.35.0 comprise : elle fait un seul
> SHA-256. Employez `hacher_mdp(mdp)`.
>
> Chaque défaut, avec les versions touchées :
> [`Fari.md`](Fari.md#chiffrement-et-mots-de-passe).

Aucun spécialiste de la sécurité n'a relu ce module de Fari. Pour des données
dont la fuite mettrait quelqu'un en danger, prenez un outil spécialisé.

## Chiffrer, déchiffrer

```
quet clef <- generer_clef_aes()
quet secret <- chiffrer_aes("été à Noël ☀", clef)
dist(type(secret), dechiffrer_aes(secret, clef))     # octets été à Noël ☀
```

| Fonction | Rend |
|---|---|
| `generer_clef_aes()` | une clef neuve : 32 octets au hasard, écrits en base64 |
| `chiffrer_aes(donnees, clef)` | des octets |
| `dechiffrer_aes(donnees, clef)` | le texte ou les octets de départ, ou une erreur |
| `dechiffrer_aes_ancien(donnees, clef)` | le texte chiffré par la 2.34.0 ou avant |
| `base64_vers_octets(texte)` | les octets écrits par `base64_encoder` |

- Un texte redevient un texte, des octets redeviennent des octets. Une autre
  valeur (un nombre, une liste) est chiffrée comme le texte que `dist` affiche.
- Chiffrer deux fois la même chose ne donne jamais le même résultat : pour
  savoir si deux secrets sont égaux, déchiffrez-les.
- Une mauvaise clef, ou des données dont un seul bit a changé, donnent une
  erreur. `dechiffrer_aes` ne rend jamais un résultat douteux.

```
quet clef <- generer_clef_aes()
assaier:
    dist dechiffrer_aes(chiffrer_aes("secret", clef), generer_clef_aes())
si damno e:
    dist "refusé"
ci fine
```

## Une clef ou un mot de passe

La clef peut être :

- **une clef de `generer_clef_aes()`** : le plus sûr, et le plus rapide ;
- **32 octets** à vous ;
- **un mot de passe** (tout autre texte, ou un entier). Fari le transforme en
  clef par Argon2id (19 Mio de mémoire, 2 passes, le minimum conseillé par
  [l'OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)),
  avec un sel au hasard rangé dans le résultat. C'est lent exprès (0,06 s par
  appel sur un Chromebook), pour gêner qui essaierait beaucoup de mots de passe.
  Un mot de passe court ou connu reste facile à deviner.

```
quet secret <- chiffrer_aes("rendez-vous à midi", "girafe-cactus-lanterne-9")
dist dechiffrer_aes(secret, "girafe-cactus-lanterne-9")
```

**Une clef ou un mot de passe perdus, ce sont des données perdues** : il n'y a
aucun autre moyen de les lire. Gardez la clef ailleurs que les données, et
jamais dans un programme que vous partagez.

## Garder le résultat

Dans un fichier, avec `ecrire_octets` et `lire_octets` ; dans une base, tel
quel, dans une colonne `BLOB`. Dans un texte ou du JSON, passez par le base64 :
`json_texte` et `ecrire_json` refusent des octets, par une erreur, et
`"{secret}"` n'écrit que le mot « Octets(40) », sans le contenu.

```
quet clef <- generer_clef_aes()
quet secret <- chiffrer_aes("été", clef)

ecrire_octets("secret.bin", secret)
dist dechiffrer_aes(lire_octets("secret.bin"), clef)

ecrire("secret.json", json_texte({"note": base64_encoder(secret)}))
quet lu <- lire_json("secret.json")
dist dechiffrer_aes(base64_vers_octets(lu["note"]), clef)
```

N'employez pas `octets_vers_texte` sur des données chiffrées : elles ne sont
pas un texte, et il les abîme.

## Données de la 2.34.0 ou d'avant

`dechiffrer_aes` les refuse, et son message renvoie ici. Il ne les lit pas
tout seul : elles n'ont pas de sceau, et accepter les deux formats permettrait
de faire passer des données fabriquées pour de vraies données.

1. Gardez une copie des anciens fichiers et la clef d'alors.
2. Ouvrez l'ancien fichier dans un éditeur de texte. S'il contient seulement un
   mot comme « Octets(18) », les données sont perdues : elles n'ont jamais été
   enregistrées.
3. Relisez avec `dechiffrer_aes_ancien` et **regardez le résultat** : ces
   données n'ont aucun contrôle, et une mauvaise clef ou des données perdues
   peuvent donner un texte illisible sans erreur.
4. Chiffrez de nouveau dans un **autre** fichier, avec une clef neuve.
5. Changez les mots de passe que ces données contenaient : les copies déjà
   faites restent mal protégées.

```
# Pour l'essai : ce que la 2.34.0 écrivait.
ecrire_octets("ancien.bin", chiffrer_xor("été à Noël ☀", "ma clef"))

quet clair <- dechiffrer_aes_ancien(lire_octets("ancien.bin"), "ma clef")
dist clair

quet clef <- generer_clef_aes()
ecrire("clef.txt", clef)
ecrire_octets("nouveau.bin", chiffrer_aes(clair, clef))
dist dechiffrer_aes(lire_octets("nouveau.bin"), lire_fichier("clef.txt")) = clair
```

| Ce que vous avez | Peut-on le relire ? |
|---|---|
| Un texte chiffré, gardé avec `ecrire_octets` | oui |
| Un texte chiffré, gardé avec `ecrire` | oui depuis la 2.31.1 ; non avant |
| Un texte chiffré, gardé dans une base SQL | oui depuis la 2.27.2 ; non avant |
| Un texte chiffré passé par `octets_vers_texte` | oui s'il n'a pas de « � » |
| Un résultat gardé en JSON, en base64 ou dans un texte | non : seul « Octets(18) » a été écrit |
| Des octets chiffrés (une image, un fichier) | non : seul « Octets(300) » a été chiffré |

Pour un ancien base64, `base64_decoder(texte)` montre ce mot. Pour des octets
chiffrés, `dechiffrer_aes_ancien` le dit, avec la bonne clef. Donnez-lui la clef
exactement comme dans l'ancien programme.

La 2.34.0 ne peut pas lire les nouvelles données.

## Mots de passe d'un programme

Pour reconnaître quelqu'un, on ne garde jamais son mot de passe, seulement une
**empreinte**, qui permet de le vérifier mais pas de le retrouver.

```
quet empreinte <- hacher_mdp("girafe-cactus-lanterne-9")    # à garder
dist verifier_mdp("girafe-cactus-lanterne-9", empreinte)
dist verifier_mdp("girafe", empreinte)
```

| Appel | Méthode | Pour garder des mots de passe ? |
|---|---|---|
| `hacher_mdp(mdp)` | Argon2id (19 Mio, 2 passes), sel au hasard | **oui** |
| `hacher_mdp(mdp, sel)`, **avec un sel choisi** | l'ancienne : un seul SHA-256 | **non** |
| `verifier_mdp(mdp, empreinte)` | celle de l'empreinte, ancienne ou nouvelle | |

`clef_depuis_mdp` et `cle_depuis_mdp` sont d'autres noms de `hacher_mdp`.

- **Ne choisissez pas le sel.** `hacher_mdp(mdp)` en tire un neuf et le range
  dans l'empreinte : il n'y a rien d'autre à garder, et deux personnes qui ont
  le même mot de passe ont des empreintes différentes.
- **Avec un sel choisi, `hacher_mdp` garde l'ancien SHA-256**, pour que les
  programmes qui recalculent une empreinte retrouvent la même. Ce calcul est
  trop rapide : qui vole ces empreintes peut essayer un très grand nombre de mots
  de passe. Ne l'employez pas dans un nouveau programme. Ce sel est un texte ;
  des octets sont refusés.
- Un mot de passe peut être un texte ou des octets : `"été"` et `octets("été")`
  sont le même.
- L'empreinte suit le format habituel d'Argon2
  (`$argon2id$v=19$m=19456,t=2,p=1$sel$empreinte`, 97 caractères) : d'autres
  programmes la lisent, et `verifier_mdp` lit les leurs.
- Une empreinte illisible répond `faux`.
- Une empreinte Argon2 dit elle-même combien de mémoire et de passes il faut
  pour la vérifier. Pour qu'une empreinte fabriquée ne bloque pas la machine,
  `verifier_mdp` refuse, par une erreur, plus de 256 Mio, ou plus de 1 Gio pour
  la mémoire multipliée par les passes. Celles de `hacher_mdp` demandent
  19 Mio et 2 passes.

### Remplacer les empreintes de la 2.34.0 ou d'avant

Elles étaient toutes en SHA-256, avec ou sans sel choisi. `verifier_mdp` les
lit toujours. On ne peut pas les convertir sans le mot de passe ; on les
remplace donc quand la personne se connecte :

```
quet empreinte <- hacher_mdp("motdepasse", "sel")       # une ancienne
quet saisi <- "motdepasse"

si verifier_mdp(saisi, empreinte):
    si non empreinte.commence_par("$argon2id$"):
        empreinte <- hacher_mdp(saisi)                  # à enregistrer
    ci fine
    dist "bienvenue"
ci fine
dist empreinte.commence_par("$argon2id$")
```

La 2.34.0 répond `faux` aux nouvelles empreintes.

### Empreintes faites d'octets

Jusqu'à la 2.34.0 comprise, `hacher_mdp(octets("…"))` calculait sur le mot
« Octets(8) », avec ou sans sel choisi. Ces empreintes ne contiennent que la
longueur du mot de passe : on ne peut pas les réparer. `verifier_mdp` leur
répond maintenant toujours `faux`, même avec le bon mot de passe ; demandez à
chaque personne d'en choisir un nouveau. Les empreintes faites d'un texte ne
sont pas touchées.

Ce programme les reconnaît, avec la 2.34.0 aussi :

```
savir faite_d_octets(empreinte):
    quet sel <- empreinte[1..-66]
    de n <- 0 jusques a 200:
        si hacher_mdp("Octets({n})", sel) = empreinte:
            rendre vrai
        ci fine
    ci fine
    rendre faux
ci fine

dist faite_d_octets("sel$44eb6328125271b2e266716e413fa588e1f7e3dbae44f8edd18e9c220b32788a")
```

## Empreintes et signatures

```
ecrire_octets("note.bin", octets("abc"))
dist sha256(lire_octets("note.bin"))
```

| Fonction | Rend, en hexadécimal |
|---|---|
| `sha256(donnees)` | l'empreinte SHA-256, celle de la commande `sha256sum` |
| `md5(donnees)` | l'empreinte MD5, seulement pour comparer avec un ancien fichier : deux fichiers différents peuvent être fabriqués pour avoir la même |
| `hmac_signer(clef, message)` | la signature HMAC-SHA-256 |

- Des octets comptent pour leur contenu, un texte pour ses octets en UTF-8, une
  autre valeur pour le texte que `dist` affiche.
- **⚠ Jusqu'à la 2.34.0 comprise, des octets comptaient pour le mot
  « Octets(3) »** : deux fichiers différents de même taille avaient la même
  empreinte et la même signature. Recalculez les empreintes de fichiers
  enregistrées avec ces versions.
- Une empreinte ne protège pas un mot de passe : employez `hacher_mdp(mdp)`.

## Ce que le chiffrement ne fait pas

- Il ne cache ni la longueur des données, ni le fait qu'elles viennent de Fari.
- Il ne dit pas si un fichier a été remplacé par une version plus ancienne,
  chiffrée avec la même clef.
- Avec une même clef de 32 octets, ne dépassez pas quatre milliards (2³²) de
  chiffrements, la limite donnée par le
  [NIST](https://csrc.nist.gov/pubs/sp/800/38/d/r1/iprd) pour AES-GCM avec une
  valeur tirée au hasard. Un mot de passe n'a pas cette limite : il donne une
  clef différente à chaque fois.
- Tout est gardé en mémoire : un fichier plus gros que la mémoire libre ne se
  chiffre pas. La clef et le texte clair n'y sont pas effacés.
- `chiffrer_xor` et `dechiffrer_xor` servent à apprendre : ils ne protègent
  rien.
- Ces fonctions ne se compilent pas avec `fari compiler` ; elles marchent avec
  `fari` et dans les programmes de `fari --empaqueter`.

## Format

Pour relire ces données sans Fari. Tout ce qui précède les données chiffrées
est couvert par le sceau (données associées de GCM).

| Octets | Contenu |
|---|---|
| 4 | `FARI` |
| 1 | format : 1 |
| 1 | 1 = clef de 32 octets ; 2 = mot de passe, par Argon2id version 1.3 (m = 19456, t = 2, p = 1) |
| 1 | 0 = texte UTF-8 ; 1 = octets |
| 16 | sel d'Argon2id, seulement pour un mot de passe |
| 12 | valeur au hasard, neuve à chaque chiffrement (nonce) |
| n | données chiffrées par AES-256-GCM |
| 16 | sceau |

Bibliothèques : [`aes-gcm`](https://docs.rs/aes-gcm/0.11.1/aes_gcm/) (déjà
employée par Fari pour HTTPS) et [`argon2`](https://docs.rs/argon2/0.6.0), du
projet RustCrypto. `aes-gcm` a été auditée par NCC Group en 2020, dans une
version plus ancienne que celle-ci. Les essais de Fari comparent ses résultats
à ceux d'OpenSSL et aux vecteurs publiés avec GCM.
