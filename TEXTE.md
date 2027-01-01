# Le texte en Fari

Un texte, en Fari, est une suite de caractères Unicode : des lettres de
toutes les langues, des accents, des symboles, des émojis. Cette page
réunit tout ce qui sert à les écrire, les découper, les chercher, les
transformer, les mettre en forme et les lire ou les écrire dans des
fichiers.

- [Premier aperçu](#premier-aperçu)
- [Écrire un texte](#écrire-un-texte)
- [Textes sur plusieurs lignes](#textes-sur-plusieurs-lignes)
- [Textes bruts](#textes-bruts)
- [Opérations](#opérations)
- [Fonctions et méthodes](#fonctions-et-méthodes)
- [Majuscules et minuscules](#majuscules-et-minuscules)
- [Chercher](#chercher)
- [Découper et assembler](#découper-et-assembler)
- [Remplacer et nettoyer](#remplacer-et-nettoyer)
- [Mise en page](#mise-en-page)
- [Formats](#formats)
- [Nombres dans un texte](#nombres-dans-un-texte)
- [Expressions régulières](#expressions-régulières)
- [Unicode](#unicode)
- [Ordre alphabétique](#ordre-alphabétique)
- [Comparer des textes](#comparer-des-textes)
- [HTML, adresses web, Markdown](#html-adresses-web-markdown)
- [Fichiers et encodages](#fichiers-et-encodages)
- [Bon à savoir](#bon-à-savoir)

Dans les exemples, `# →` indique ce qu'affiche la ligne ; quand elle
affiche plusieurs lignes, elles sont séparées par ` / `.

## Premier aperçu

```
quet nom <- "Adélaïde"
dist "Bonjour {nom} !"                      # → Bonjour Adélaïde !
dist nom.majuscules()                       # → ADÉLAÏDE
dist longueur(nom)                          # → 8
dist nom[1..3]                              # → Adé
dist "Prix : {12.5:.2f} €"                  # → Prix : 12.50 €
dist "a,b,,c".diviser(",")                  # → ["a", "b", "", "c"]
dist regex_trouver_tout(r"\d+", "3 pommes et 12 poires")   # → ["3", "12"]
dist trier_alphabetique(["été", "Zèbre", "eau"])            # → ["eau", "été", "Zèbre"]
```

## Écrire un texte

Un texte s'écrit entre guillemets doubles ou simples, au choix :
`"l'eau"` et `'il dit "oui"'` évitent d'échapper le guillemet de
l'intérieur. Une barre oblique inverse donne les caractères spéciaux :

| Écrit | Caractère |
|---|---|
| `\n` | fin de ligne |
| `\t` | tabulation |
| `\r` | retour chariot |
| `\"` `\'` | guillemet |
| `\\` | barre oblique inverse |
| `\u{E9}` | le caractère de ce code Unicode (1 à 6 chiffres hexadécimaux) |

Toute autre barre oblique inverse reste telle quelle (`"\d"` donne `\d`),
ce qui laisse écrire les motifs d'expressions régulières sans les doubler.

Entre accolades, une expression est calculée et son résultat mis à sa
place ; `{{` et `}}` donnent une accolade ; `\{` empêche aussi le calcul
mais garde sa barre (utile dans un motif). Après `:`, un format (voir
[Formats](#formats)) :

```
quet x <- 7
dist "x vaut {x}, son carré {x * x}"        # → x vaut 7, son carré 49
dist "{{x}} et \{x}"                        # → {x} et \{x}
dist "{x:03d} {x / 3:.3f} {x:>5}|"          # → 007 2.333     7|
dist "caf\u{E9} \u{1F600}"                  # → café 😀
```

Entre parenthèses ou crochets, un texte peut continuer sur la ligne
suivante : les deux morceaux sont recollés par une espace.

## Textes sur plusieurs lignes

Entre trois guillemets, `"""…"""` (ou `'''…'''`), un texte garde ses fins
de ligne. La ligne des guillemets ouvrants et celle des guillemets
fermants ne comptent pas quand elles sont vides, et la marge commune à
toutes les lignes est retirée : le texte peut suivre l'indentation du
programme.

```
quet titre <- "Liste"
quet page <- """
    <h1>{titre}</h1>
    <ul>
      <li>un</li>
    </ul>
    """
dist page                                   # → <h1>Liste</h1> / <ul> /   <li>un</li> / </ul>
dist longueur(page.lignes())                # → 4
quet deux_lignes <- """un
deux"""
dist deux_lignes                             # → un / deux
quet phrase <- """
    une très longue ligne \
    coupée en deux
    """
dist phrase                                 # → une très longue ligne coupée en deux
```

Les échappements et les accolades y fonctionnent comme dans les autres
textes ; une `\` en fin de ligne joint deux lignes.

## Textes bruts

Précédé d'un `r`, un texte est **brut** : ni échappement ni accolades,
chaque caractère compte pour lui-même. C'est l'écriture la plus simple
pour les motifs d'expressions régulières et les chemins Windows.

```
dist r"\d{3}\n"                             # → \d{3}\n
dist longueur(r"\n")                        # → 2
dist r'C:\Users\{nom}'                      # → C:\Users\{nom}
quet latex <- r"""
    \section{Titre}
    \label{sec:1}
    """
dist latex                                  # → \section{Titre} / \label{sec:1}
```

Un texte brut s'arrête au premier guillemet du même genre : pour en
mettre un dedans, prendre l'autre genre (`r'"\w+"'`) ou les trois
guillemets.

## Opérations

```
quet t <- "Bonjour"
dist t + " !"                               # → Bonjour !
dist "ab" * 3                               # → ababab
dist "jour" in t                            # → vrai
dist "nuit" non in t                        # → vrai
dist longueur(t)                            # → 7
dist t[1]                                   # → B
dist t[-1]                                  # → r
dist t[2..4]                                # → onj
dist t[..3]                                 # → Bon
dist t[4..]                                 # → jour
dist t[1..7 pas 2]                          # → Bnor
dist "poire" < "pomme"                      # → vrai
dist "A" + 1                                # → A1
dist texte(3.5) + "!"                       # → 3.5!
dist liste("été")                           # → ["é", "t", "é"]
```

Les positions commencent à **1** ; une position négative compte depuis la
fin. Une tranche `a..b` comprend ses deux bornes.

Un texte ne se modifie pas sur place : une affectation à une position ou
à une tranche fabrique un nouveau texte et le range dans la variable.

```
quet t <- "chat"
t[1] <- "C"
dist t                                      # → Chat
t[2..3] <- "HA"
dist t                                      # → CHAt
t[-1] <- "teau"
dist t                                      # → CHAteau
```

Parcourir un texte donne ses caractères un à un :

```
quet voyelles <- 0
por cadhuna c in "oiseau":
    si c in "aeiouy": voyelles +<- 1
ci fine
dist voyelles                               # → 5
```

## Fonctions et méthodes

Chaque fonction de cette page qui prend le texte en premier argument
s'écrit aussi comme une méthode : `majuscules(t)` et `t.majuscules()`,
`aligner_droite(t, 10)` et `t.aligner_droite(10)` sont la même chose. Pour
les expressions régulières, dont le motif vient en premier,
`t.regex_teste(motif)` vaut `regex_teste(motif, t)`.

Quelques méthodes ont aussi leur nom court ou anglais : `.longueur()`,
`.trouver(x)` (comme `chercher`), `.repeter(n)`, `.inverser()`,
`.supprimer_espaces()` (`strip`), `.est_vide()`, `.est_numerique()`,
`.rembourrer(n, c)` (à gauche, comme `zfill`), `.upper()`,
`.lower()`, `.split(…)`, `.replace(…)`, `.starts_with(…)`…

```
dist "fari".majuscules()                    # → FARI
dist "42".rembourrer(5, "0")                # → 00042
dist "abc".inverser()                       # → cba
dist " 12.5 ".est_numerique()               # → vrai
dist "nan".est_numerique()                  # → faux
dist "a-b".regex_remplacer(r"\W", "_")      # → a_b
dist "bonjour".majuscle()                   # → ✦ Méthode 'majuscle' inconnue
```

Un nom mal tapé est signalé avec le nom le plus proche
(« Vouliez-vous dire « majuscule » ? »).

## Majuscules et minuscules

```
dist majuscules("équipe ß")                 # → ÉQUIPE SS
dist minuscules("ÉTÉ")                      # → été
dist capitaliser("été indien")              # → Été indien
dist titre("jean-pierre de l'isle")         # → Jean-Pierre De L'isle
dist est_majuscules("ÉTÉ 2026")             # → vrai
dist est_minuscules("été")                  # → vrai
dist est_lettres("Ça")                      # → vrai
dist est_chiffres("2026")                   # → vrai
dist est_alphanumerique("R2D2")             # → vrai
dist est_espaces(" \t")                     # → vrai
dist est_ascii("café")                      # → faux
```

`capitaliser` ne touche qu'au premier caractère ; `titre` met une
majuscule au début de chaque mot (après une espace ou un trait d'union) et
le reste en minuscules. Les `est_…` sont faux pour un texte vide ;
`est_majuscules` et `est_minuscules` ne regardent que les lettres.

## Chercher

```
quet t <- "le chat et le chien"
dist contient(t, "chat")                    # → vrai
dist commence_par(t, "le")                  # → vrai
dist finit_par(t, "chien")                  # → vrai
dist chercher(t, "le")                      # → 1
dist chercher_dernier(t, "le")              # → 12
dist chercher(t, "loup")                    # → -1
dist compter(t, "ch")                       # → 2
dist compter_mots(t)                        # → 5
dist compter_caracteres("été")              # → 3
```

`chercher` et `chercher_dernier` donnent une position à partir de 1, ou
`-1`. Sur une liste, ils cherchent un élément égal.

## Découper et assembler

```
dist diviser("un deux  trois")              # → ["un", "deux", "trois"]
dist diviser("a;b;c", ";")                  # → ["a", "b", "c"]
dist diviser("a;b;c", ";", 1)               # → ["a", "b;c"]
dist diviser("abc", "")                     # → ["a", "b", "c"]
dist lignes("un\ndeux\r\ntrois")            # → ["un", "deux", "trois"]
dist joindre(["a", "b", "c"], ", ")         # → a, b, c
dist ["a", "b"].joindre("-")                # → a-b
dist sous_chaine("bonjour", 4, 7)           # → jour
dist supprimer_prefixe("re-lire", "re-")    # → lire
dist supprimer_suffixe("photo.png", ".png") # → photo
dist graphemes("é🇫🇷")                       # → ["é", "🇫🇷"]
```

`diviser` sans séparateur coupe aux espaces (plusieurs comptent pour
une) ; le troisième argument limite le nombre de coupures. `lignes`
reconnaît les fins de ligne `\n` et `\r\n`.

## Remplacer et nettoyer

```
dist remplacer("a.b.c", ".", "-")           # → a-b-c
dist remplacer("a.b.c", ".", "-", 1)        # → a-b.c
dist "  bonjour  ".supprimer_espaces()      # → bonjour
dist epurer("  bonjour  ")                  # → bonjour
dist "[" + "  xx  ".supprimer_espaces_debut() + "]"   # → [xx  ]
dist sans_accents("Ça été déjà Noël")       # → Ca ete deja Noel
dist chiffre_cesar("Bonjour", 3)            # → Erqmrxu
dist chiffre_cesar("Erqmrxu", -3)           # → Bonjour
dist rot13("Fari")                          # → Snev
```

`sans_accents` retire les signes qui s'ajoutent à une lettre (accents,
cédille, tréma) ; les lettres comme `œ`, `ß` ou `ø` restent. Le chiffre de
César décale les lettres de A à Z ; un décalage négatif déchiffre.

## Mise en page

```
dist "[" + aligner_droite("42", 6) + "]"    # → [    42]
dist "[" + aligner_gauche("42", 6, ".") + "]"   # → [42....]
dist "[" + centrer("titre", 11, "*") + "]"  # → [***titre***]
dist tronquer("Une phrase bien trop longue", 15)   # → Une phrase b...
dist tronquer("Une phrase bien trop longue", 15, "…")   # → Une phrase bie…
dist envelopper_texte("Le petit chat est mort de froid ce matin", 16)   # → Le petit chat / est mort de / froid ce matin
dist texte_envelopper_lignes("un deux trois", 7)    # → ["un deux", "trois"]
dist texte_indenter("a\nb", "> ")           # → > a / > b
dist texte_dedenter("    a\n      b")       # → a /   b
dist largeur_affichage("日本")              # → 4
```

Les largeurs comptent les caractères ; `largeur_affichage` compte les
colonnes d'un terminal, où un idéogramme ou un émoji en prend deux.
`envelopper_texte` coupe entre les mots (un mot plus long que la ligne
reste entier) et garde les paragraphes séparés par une ligne vide.

## Formats

`formater(x, spéc)` et `"{x:spéc}"` suivent le mini-langage de format de
Python :

```text
[[remplissage]alignement][signe][z][#][0][largeur][groupes][.précision][type]
```

| Partie | Sens |
|---|---|
| alignement | `<` à gauche, `>` à droite, `^` au centre, `=` remplissage après le signe |
| signe | `+` toujours, `-` pour les négatifs seulement, espace : une espace devant les positifs |
| `z` | `-0.0` s'écrit `0.0` |
| `#` | forme alternative : `0b`, `0o`, `0x` devant les entiers, point toujours écrit |
| `0` | zéros entre le signe et les chiffres |
| groupes | `,` ou `_` entre les milliers |
| types d'entiers | `d` décimal, `b` binaire, `o` octal, `x` `X` hexadécimal, `c` caractère, `n` |
| types de réels | `f` `F` virgule fixe, `e` `E` scientifique, `g` `G` général, `%` pourcentage, `n` |
| `s` | texte |

```
dist formater(3.14159, ".2f")               # → 3.14
dist formater(1234567, ",")                 # → 1,234,567
dist formater(1234567.891, "_.1f")          # → 1_234_567.9
dist formater(42, "08b")                    # → 00101010
dist formater(255, "#x")                    # → 0xff
dist formater(0.256, ".1%")                 # → 25.6%
dist formater(12345.678, ".3e")             # → 1.235e+04
dist formater(-5, "+06d")                   # → -00005
dist "[" + formater("ok", "^8") + "]"       # → [   ok   ]
dist formater(65, "c")                      # → A
dist formater(0.1 + 0.2)                    # → 0.3
dist formater(0.1 + 0.2, "")                # → 0.30000000000000004
dist "{9.8123 m/s²:.2f}"                    # → 9.81 m/s²
```

Sans format, `formater(x)` et `"{x}"` écrivent un nombre comme `dist` :
un réel avec au plus 10 chiffres après la virgule. Avec un format qui ne
donne pas de type (`""`, `">12"`…), un réel s'écrit en entier, au plus
court qui se relit à l'identique. Une grandeur avec unité se formate
comme son nombre, suivi de l'unité.

Pour écrire un nombre à la française, `formater_nombre(n, décimales=2,
séparateur=" ", virgule=".")` :

```
dist formater_nombre(1234567.891)           # → 1 234 567.89
dist formater_nombre(1234567.891, 2, " ", ",")   # → 1 234 567,89
dist formater_nombre(-0.001, 2)             # → 0.00
dist formater_nombre(10 ** 20, 0, ".")      # → 100.000.000.000.000.000.000
dist formater_duree(3725)                   # → 1h 02m 05s
dist formater_duree(59.6)                   # → 1m 00s
```

## Nombres dans un texte

```
dist entier("42") + 1                       # → 43
dist reel("3.5") * 2                        # → 7.0
dist en_binaire(10)                         # → 1010
dist en_binaire(-5)                         # → -101
dist en_hexadecimal(255)                    # → ff
dist en_octal(8)                            # → 10
dist depuis_binaire("0b1010")               # → 10
dist depuis_hexadecimal("-FF")              # → -255
dist depuis_hexadecimal("ffff_ffff_ffff_ffff_ff")   # → 4722366482869645213695
dist depuis_octal("17")                     # → 15
dist compter_bits(255)                      # → 8
dist ord("é")                               # → 233
dist chr(9731)                              # → ☃
dist depuis_binaire("102")                  # → ✦ n'est pas un nombre en base 2
```

Les conversions de base acceptent les entiers de toute taille, un signe,
le préfixe (`0b`, `0o`, `0x`) et des `_` entre les chiffres.

## Expressions régulières

Les motifs suivent la syntaxe du moteur `regex` de Rust, proche de celle
de Python et de Perl : `\d`, `\w`, `\s`, `[a-z]`, `+`, `*`, `?`, `{2,4}`,
`^`, `$`, `\b`, groupes `( )`, groupes nommés `(?<nom>…)` ou
`(?P<nom>…)`, groupes sans capture `(?:…)`, alternatives `|`, options
`(?i)` (sans tenir compte de la casse), `(?m)` (`^` et `$` à chaque
ligne), `(?s)` (`.` prend aussi les fins de ligne). Les classes Unicode
fonctionnent (`\p{L}` : une lettre de n'importe quelle langue ;
`\w` comprend les lettres accentuées). Il n'y a **pas** de références
arrière (`\1`) ni de regards en avant ou en arrière (`(?=…)`) : le moteur
garantit en échange un temps proportionnel à la longueur du texte.

| Fonction | Résultat |
|---|---|
| `regex_teste(motif, texte)` | `vrai` si le motif est trouvé |
| `regex_chercher(motif, texte)` | la première correspondance, ou `nul` |
| `regex_trouver_tout(motif, texte)` | toutes les correspondances |
| `regex_groupes(motif, texte)` | les groupes de la première correspondance (`nul` pour un groupe absent) |
| `regex_groupes_tous(motif, texte)` | les groupes de chaque correspondance |
| `regex_groupes_nommes(motif, texte)` | les groupes nommés, dans un dictionnaire |
| `regex_diviser(motif, texte)` | les morceaux entre les correspondances |
| `regex_remplacer(motif, texte, remplacement)` | le texte, correspondances remplacées |

```
quet d <- "né le 14/07/1789 à Paris"
dist regex_teste(r"\d{4}", d)               # → vrai
dist regex_chercher(r"\d+/\d+/\d+", d)      # → 14/07/1789
dist regex_groupes(r"(\d+)/(\d+)/(\d+)", d) # → ["14", "07", "1789"]
dist regex_groupes_tous(r"(\w)(\d)", "a1 b2")   # → [["a", "1"], ["b", "2"]]
dist regex_groupes_nommes(r"(?<jour>\d+)/(?<mois>\d+)", d)   # → {jour: "14", mois: "07"}
dist regex_diviser(r"[,;]\s*", "a, b;c")    # → ["a", "b", "c"]
dist regex_remplacer(r"(\d+)/(\d+)/(\d+)", d, "$3-$2-$1")   # → né le 1789-07-14 à Paris
dist regex_remplacer(r"(?i)paris", d, "PARIS")   # → né le 14/07/1789 à PARIS
dist regex_trouver_tout(r"\p{Lu}\w+", "Jean et Éloïse")    # → ["Jean", "Éloïse"]
dist regex_teste(r"(", "x")                 # → ✦ motif « ( » invalide
```

Dans le remplacement, `$1`, `$2`… (ou `${nom}`) sont les groupes et `$$`
un dollar. Le remplacement peut aussi être une **fonction** : elle reçoit
la correspondance puis ses groupes (autant qu'elle a de paramètres) et
rend le texte à mettre à la place.

```
dist regex_remplacer(r"\d+", "3 pommes, 12 poires", savir(n): texte(entier(n) * 2))   # → 6 pommes, 24 poires
savir initiale(mot, premiere):
    rendre premiere.majuscules() + "."
ci fine
dist regex_remplacer(r"\b(\w)\w*", "jean paul", initiale)   # → J. P.
```

Les motifs compilés sont gardés en mémoire : une boucle qui applique le
même motif à chaque ligne d'un fichier ne le recompile pas.

## Unicode

Un caractère, pour Fari, est un **point de code** Unicode : `longueur`,
les positions et les tranches les comptent. Ce qu'on voit comme un seul
caractère peut en compter plusieurs (une lettre suivie d'un accent qui se
combine, un drapeau, certains émojis) : `graphemes` les regroupe.

```
quet e <- "e\u{301}"
dist longueur(e)                            # → 2
dist longueur(graphemes(e))                 # → 1
dist e == "é"                               # → faux
dist unicode_normaliser(e) == "é"           # → vrai
dist unicode_normaliser("ﬁ", "NFKC")        # → fi
dist unicode_nom("é")                       # → LATIN SMALL LETTER E WITH ACUTE
dist unicode_caractere("snowman")           # → ☃
dist unicode_point("€")                     # → U+20AC
dist unicode_categorie("é")                 # → Ll
dist unicode_categorie("5")                 # → Nd
dist unicode_categorie("€")                 # → Sc
```

`unicode_normaliser(t, forme)` : `NFC` (par défaut, caractères
assemblés), `NFD` (lettre et accents séparés), `NFKC`, `NFKD` (en plus,
les variantes de présentation ramenées au caractère ordinaire :
ligatures, exposants, chiffres entourés…). Deux textes qui s'affichent de
la même façon peuvent différer tant qu'ils ne sont pas normalisés.

`unicode_nom` donne le nom officiel (Unicode 17), ou `nul` pour un
caractère qui n'en a pas ; `unicode_caractere` fait l'inverse, sans
tenir compte des majuscules, espaces, `-` et `_`. `unicode_categorie`
donne la catégorie générale : `Lu` lettre majuscule, `Ll` minuscule,
`Lt`, `Lm`, `Lo` autres lettres, `Mn` `Mc` `Me` marques (accents qui se
combinent…), `Nd` chiffre, `Nl` `No` autres nombres, `Pc` `Pd` `Ps` `Pe`
`Pi` `Pf` `Po` ponctuation, `Sm` symbole mathématique, `Sc` monétaire,
`Sk` `So` autres symboles, `Zs` espace, `Zl` `Zp` séparateurs, `Cc`
contrôle, `Cf` format, `Co` usage privé, `Cn` non attribué.

## Ordre alphabétique

`trier` range les textes dans l'ordre des codes Unicode : les majuscules
avant les minuscules, les lettres accentuées après `z`. Pour l'ordre du
dictionnaire, `trier_alphabetique(liste, langue="fr")` et
`comparer_textes(a, b, langue="fr")` (-1, 0 ou 1) suivent les règles de
la langue (Unicode CLDR) : les accents et les majuscules ne départagent
que des mots par ailleurs égaux.

```
quet mots <- ["été", "Zèbre", "eau", "École", "zéro", "ete"]
dist trier(mots)                            # → ["Zèbre", "eau", "ete", "zéro", "École", "été"]
dist trier_alphabetique(mots)               # → ["eau", "École", "ete", "été", "Zèbre", "zéro"]
dist trier_alphabetique(["ö", "z", "o"], "sv")   # → ["o", "z", "ö"]
dist trier_alphabetique(["ö", "z", "o"], "de")   # → ["o", "ö", "z"]
dist comparer_textes("été", "Ete")          # → 1
dist comparer_textes("a", "B")              # → -1
```

## Comparer des textes

```
dist distance_levenshtein("chat", "chien")  # → 3
dist similarite_texte("bonjour", "bonsoir") # → 0.7142857143
dist palindrome("Ésope reste ici et se repose")   # → vrai
dist anagramme("Marie", "aimer")            # → vrai
dist anagramme("chien", "niche")            # → vrai
```

`distance_levenshtein` compte les caractères à ajouter, retirer ou
changer pour passer d'un texte à l'autre ; `similarite_texte` la ramène
entre 0 (rien en commun) et 1 (identiques). `palindrome` et `anagramme`
ne regardent que les lettres (et les chiffres pour `palindrome`), sans
majuscules ni accents.

## HTML, adresses web, Markdown

```
dist encoder_html("<a href='x'>&</a>")      # → &lt;a href=&#x27;x&#x27;&gt;&amp;&lt;/a&gt;
dist decoder_html("&lt;p&gt; caf&eacute; &#x2603; &amp")   # → <p> café ☃ &
dist encoder_url("été à Paris")             # → %C3%A9t%C3%A9%20%C3%A0%20Paris
dist encoder_url("a b/c?d", "/")            # → a%20b/c%3Fd
dist decoder_url("%C3%A9t%C3%A9+%C3%A0")    # → été à
dist email_analyser("ada@exemple.fr")       # → {utilisateur: "ada", domaine: "exemple.fr", valide: vrai}
dist email_analyser("ada@@x")["valide"]     # → faux
dist email_extraire_adresses("écrire à a@b.fr ou c.d@e.org")   # → ["a@b.fr", "c.d@e.org"]
```

`decoder_html` suit la norme HTML : les 2231 entités nommées, avec ou sans
`;` quand la norme l'admet, et les références numériques. `encoder_url`
encode en UTF-8 tout ce qui n'est pas une lettre ou un chiffre ASCII,
`-`, `_`, `.`, `~` ou un caractère donné en second argument ;
`decoder_url` fait l'inverse, et y lit `+` comme une espace (formulaires).

`markdown_vers_html_simple` connaît les titres, paragraphes, listes,
citations, blocs de code, lignes horizontales, `**gras**`, `*italique*`,
`` `code` `` et `[liens](adresse)` ; le reste du texte est échappé.

```
quet md <- """
    # Titre
    Du **gras** et un [lien](https://fari.example).

    - un
    - deux
    """
dist markdown_vers_html_simple(md)          # → <h1>Titre</h1> / <p>Du <strong>gras</strong> et un <a href="https://fari.example">lien</a>.</p> / <ul> / <li>un</li> / <li>deux</li> / </ul>
```

## Fichiers et encodages

`lire(chemin)` rend le contenu d'un fichier, `ecrire(chemin, texte)` le
remplace, `ajouter_fichier(chemin, texte)` écrit à la suite. Par défaut
le texte est en UTF-8 ; un dernier argument donne un autre encodage :

| Encodage | Noms admis |
|---|---|
| UTF-8 | `"utf-8"` (par défaut) |
| latin-1 (ISO-8859-1) | `"latin-1"`, `"iso-8859-1"` |
| Windows-1252 (latin-1 avec `€`, `œ`, `’`, `…`) | `"windows-1252"`, `"cp1252"` |
| UTF-16 | `"utf-16"` (marque d'ordre des octets), `"utf-16le"`, `"utf-16be"` |

```
ecrire("menu.txt", "Crème brûlée : 5 €", "windows-1252")
dist longueur(lire_octets("menu.txt"))      # → 18
dist lire("menu.txt", "windows-1252")       # → Crème brûlée : 5 €
dist lire("menu.txt")                       # → ✦ le fichier n'est pas en UTF-8
dist longueur(octets("€", "windows-1252"))    # → 1
dist longueur(octets("€"))                  # → 3
dist octets("€", "latin-1")                 # → ✦ « € » (U+20AC) n'existe pas en latin-1
dist octets_vers_texte(octets("é"))         # → é
dist octets_vers_texte(octets("é", "utf-16le"), "utf-16le")   # → é
supprimer_fichier("menu.txt")
```

Des octets s'utilisent comme une liste de nombres de 0 à 255 : `o[i]`
en lit un, `o[a..b]` en découpe d'autres octets, `por cadhuna x in o`
les parcourt.

```
o <- octets("é€")
dist longueur(o)                     # → 5
dist o[1]                            # → 195
dist [x por cadhuna x in o[1..2]]    # → [195, 169]
dist octets_vers_texte(o[3..])       # → €
```

Dans un ensemble, dans `unique` et comme clef d'un dictionnaire, des octets
comptent pour leur contenu. Les clefs d'un dictionnaire sont du texte : celle
d'octets les écrit tous, en hexadécimal.

```
quet d <- {octets("é"): 1, octets("è"): 2}
dist d[octets("è")]                  # → 2
dist d.clefs()                       # → ["Octets(2, c3a9)", "Octets(2, c3a8)"]
dist longueur(unique([octets("é"), octets("è"), octets("é")]))    # → 2
```

Des octets n'ont pas de place dans un texte. `json_texte`, `ecrire_json`,
`ecrire_csv`, `ecrire_yaml`, `config_sauvegarder` et `env_definir` les refusent
et disent où ils sont. `base64_encoder(o)` garde leur contenu exact ;
`octets_vers_texte(o)` convient si c'est du texte. `http_post` envoie des
octets tels quels.

```
quet photo <- octets("é")
dist json_texte({"nom": "Léa", "photo": photo})      # → ✦ des octets ne s'écrivent pas dans un texte (Octets(2), à ["photo"])
dist json_texte({"photo": base64_encoder(photo)}, faux)    # → {"photo":"w6k="}
dist base64_vers_octets("w6k=") = photo              # → vrai
```

`lire` refuse un fichier qui n'est pas dans l'encodage annoncé (rien
n'est remplacé en silence) et propose les autres encodages ;
`octets_vers_texte` remplace au contraire chaque octet incompréhensible
par « � ». La marque d'ordre des octets (BOM) qui ouvre un fichier UTF-8
ou UTF-16 est retirée à la lecture. `lire_octets` et `ecrire_octets`
lisent et écrivent les octets tels quels.

Sur le réseau, `telecharger(url)` rend le texte d'une page (en UTF-8),
`telecharger_octets(url)` ses octets (pour un autre encodage :
`octets_vers_texte(telecharger_octets(url), "latin-1")`), et
`telecharger(url, chemin)` enregistre la réponse telle quelle dans un
fichier (archive, image…) et rend le nombre d'octets écrits ; le fichier
n'apparaît qu'une fois complet. Une adresse introuvable donne une erreur
qui dit la réponse du serveur (« le serveur a répondu 404 (introuvable)
pour … »).

## Bon à savoir

- `"5" + 3` donne `53` : `+` avec un texte colle les textes. Pour
  calculer, convertir d'abord : `entier("5") + 3`.
- `trier` compare les codes des caractères ; pour un ordre de
  dictionnaire, `trier_alphabetique`.
- `t[i]` est un caractère au sens d'Unicode ; pour ce qu'on voit à
  l'écran (une lettre et ses accents, un drapeau), `graphemes(t)`.
- Les expressions régulières n'ont ni références arrière ni regards en
  avant : en échange, aucun motif ne peut bloquer le programme.
- Les textes bruts (`r"…"`) évitent de doubler les `\` et ne calculent
  pas les `{…}` : la bonne écriture pour les motifs.
