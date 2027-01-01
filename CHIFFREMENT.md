# Chiffrement

Protéger un texte ou un fichier par une clef ou un mot de passe, avec une
méthode connue (AES-256-GCM) et des bibliothèques connues. Référence générale
du langage : [`Fari.md`](Fari.md).

> **⚠ Jusqu'à la version 2.34.0 comprise, `chiffrer_aes` n'était pas du
> chiffrement** : un simple « ou exclusif » (XOR) avec la clef. Cette page
> décrit la version suivante, **pas encore publiée**. Si vous vous êtes servi de
> `chiffrer_aes` avec une version publiée, considérez ces données comme non
> protégées et lisez
> [« Données de la 2.34.0 ou d'avant »](#données-de-la-2340-ou-davant).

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
écrits directement, des octets y deviennent le mot « Octets(54) » et leur
contenu est perdu.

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
2. Relisez avec `dechiffrer_aes_ancien` et **regardez le résultat** : ces
   données n'ont aucun contrôle, et une mauvaise clef peut donner un texte
   illisible sans erreur.
3. Chiffrez de nouveau dans un **autre** fichier, avec une clef neuve.
4. Changez les mots de passe que ces données contenaient : les copies déjà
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
| Un texte chiffré, gardé avec `ecrire`, `ecrire_octets` ou dans une base | oui |
| Un texte chiffré passé par `octets_vers_texte` | oui s'il n'a pas de « � » |
| Un résultat gardé en JSON, en base64 ou dans un texte | non : seul « Octets(16) » a été écrit |
| Des octets chiffrés (une image, un fichier) | non : seul « Octets(22) » a été chiffré |

Dans les cas perdus, `dechiffrer_aes_ancien` le dit au lieu de rendre un faux
résultat. Donnez-lui la clef exactement comme dans l'ancien programme.

La 2.34.0 ne peut pas lire les nouvelles données.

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
