//! Fonctions employées comme valeurs : appel d'une valeur, et prédéfinies
//! qui prennent une fonction et la rappellent (`filtrer`, `cartographier`,
//! `reduire`, `trier_par`…), avec les règles de l'interpréteur
//! (`builtins::algo`).
//!
//! Une fonction compilée s'appelle par sa porte d'entrée
//! (`fari_abi::Porte`). Une erreur de la fonction rappelée reste dans le
//! contexte telle quelle (avec sa ligne, s'il en a une), comme dans
//! l'interpréteur, qui la propage sans la changer.

use fari_abi::predefinie::Fonction;
use fari_abi::{etiquette, Contexte, Porte, Valeur};
use indexmap::IndexMap;

use crate::objets;
use crate::operations;
use crate::services;
use crate::valeur::{self, vue, NUL, V};

/// Valeurs dont on possède une référence chacune, relâchées à la fin
/// (erreur comprise).
struct Tenues(Vec<Valeur>);

impl Tenues {
    /// Les valeurs, dont l'appelant prend les références.
    fn prendre(mut self) -> Vec<Valeur> {
        std::mem::take(&mut self.0)
    }
}

impl Drop for Tenues {
    fn drop(&mut self) {
        for v in self.0.drain(..) {
            // SAFETY : chaque valeur a une référence qui nous appartient.
            unsafe { objets::relacher(v) };
        }
    }
}

/// Appelle la valeur `f` avec `args` (empruntés), comme `call_user_func`
/// de l'interpréteur : les erreurs de l'appel lui-même (valeur qui ne
/// s'appelle pas, trop d'arguments, paramètre manquant ou de mauvais type)
/// sont notées à la ligne `ligne` (0 : aucune), celles du corps gardent la
/// leur. `None` : l'erreur est dans le contexte.
///
/// # Safety
/// `ctx` : le contexte du programme ; des valeurs valides.
pub unsafe fn appeler(ctx: *mut Contexte, f: Valeur, args: &[Valeur], ligne: usize) -> Option<Valeur> {
    let V::Fonction(o) = vue(f) else {
        services::lever_a_la_ligne(ctx, format!("'{}' n'est pas appelable.", vue(f).type_nom()), ligne);
        return None;
    };
    if args.len() > o.nb_params {
        let message = format!("'{}' : trop d'arguments (attendu {}, reçu {}).", o.nom(), o.nb_params, args.len());
        services::lever_a_la_ligne(ctx, message, ligne);
        return None;
    }
    // SAFETY : `code` est l'adresse d'une porte produite par le compilateur.
    let porte = std::mem::transmute::<usize, Porte>(o.code);
    let mut sortie = NUL;
    porte(ctx, f.etiquette, f.charge, args.as_ptr(), args.len() as u64, ligne as u64, &mut sortie);
    if (*ctx).erreur != 0 {
        return None;
    }
    Some(sortie)
}

/// Valeur de vérité d'un résultat (relâché).
unsafe fn vrai(r: Valeur) -> bool {
    let oui = vue(r).vrai();
    objets::relacher(r);
    oui
}

fn est_fonction(v: Option<&Valeur>) -> bool {
    v.is_some_and(|v| v.etiquette == etiquette::FONCTION)
}

/// Nom de la prédéfinie dans ses messages (celui de l'interpréteur, quel
/// que soit l'alias appelé).
fn nom_message(fonction: Fonction) -> &'static str {
    match fonction {
        Fonction::Filtrer => "filtrer",
        Fonction::Cartographier => "cartographier",
        Fonction::Reduire => "reduire",
        Fonction::Partition => "partition",
        Fonction::TrierPar => "trier_par",
        Fonction::PrendreTantQue => "prendre_tant_que",
        Fonction::GrouperPar => "grouper_par",
        Fonction::CompterSi => "compter_si",
        Fonction::Tout => "tout",
        Fonction::Aucun => "aucun",
        Fonction::Certains => "certains",
        Fonction::Memoiser => "memoiser",
        Fonction::RepeterAppliquer => "repeter_appliquer",
        _ => "",
    }
}

/// Prédéfinie qui rappelle une fonction (`fonction`) ; `trier(l, f)` arrive
/// ici comme `trier_par`. `None` : l'erreur est dans le contexte.
///
/// # Safety
/// `ctx` : le contexte du programme ; des arguments valides.
pub unsafe fn predefinie(ctx: *mut Contexte, fonction: Fonction, args: &[Valeur], ligne: usize) -> Option<Valeur> {
    let nom = nom_message(fonction);
    let echec = |message: String| {
        services::lever_a_la_ligne(ctx, message, ligne);
        None
    };
    match fonction {
        Fonction::Memoiser => {
            if !est_fonction(args.first()) {
                return echec("memoiser(): fonction requise.".into());
            }
            let Some(arg) = args.get(1) else {
                return echec("memoiser(): argument requis.".into());
            };
            appeler(ctx, args[0], &[*arg], ligne)
        }
        Fonction::SiAlors => {
            let cond = args.first().is_some_and(|c| vue(*c).vrai());
            let branche = args.get(if cond { 1 } else { 2 });
            match branche {
                Some(f) if f.etiquette == etiquette::FONCTION => appeler(ctx, *f, &[], ligne),
                _ => Some(NUL),
            }
        }
        Fonction::RepeterAppliquer => {
            if !est_fonction(args.first()) {
                return echec("repeter_appliquer(): fonction requise.".into());
            }
            let mut val = args.get(1).copied().unwrap_or(NUL);
            objets::retenir(val);
            let n = args.get(2).and_then(|v| vue(*v).en_entier()).unwrap_or(1);
            for _ in 0..n.max(0) {
                let r = appeler(ctx, args[0], &[val], ligne);
                objets::relacher(val);
                val = r?;
            }
            Some(val)
        }
        Fonction::Composer => echec("composer(): utilisez des fonctions imbriquées en Fari.".into()),
        Fonction::Currifier => echec("currifier(): utilisez des closures en Fari.".into()),
        // `partition("do ré mi")` : le module de musique.
        Fonction::Partition if matches!(args.first().map(|v| vue(*v)), Some(V::Texte(_))) => echec(
            "la fonction « partition » d'un texte (partition musicale) : pas encore prise en charge par les programmes \
             compilés (l'interpréteur l'exécute : « fari programme.fari »)."
                .into(),
        ),
        _ => {
            // Une liste, puis (sauf `tout`, `aucun`, `certains`, qui s'en
            // passent) une fonction.
            let Some(V::Liste(l)) = args.first().map(|v| vue(*v)) else {
                return echec(format!("{nom}(): liste requise."));
            };
            let avec_fonction = est_fonction(args.get(1));
            let sans_fonction_permis = matches!(fonction, Fonction::Tout | Fonction::Aucun | Fonction::Certains);
            if !avec_fonction && !sans_fonction_permis {
                return echec(format!("{nom}(): fonction requise."));
            }
            // Les éléments au départ : la fonction peut modifier la liste.
            let elements = Tenues(objets::copies(l.elements()));
            let f = args.get(1).copied().unwrap_or(NUL);
            parcourir(ctx, fonction, f, avec_fonction, &elements.0, args, ligne)
        }
    }
}

/// Prédéfinies qui parcourent une liste (`elements`, empruntés).
unsafe fn parcourir(
    ctx: *mut Contexte,
    fonction: Fonction,
    f: Valeur,
    avec_fonction: bool,
    elements: &[Valeur],
    args: &[Valeur],
    ligne: usize,
) -> Option<Valeur> {
    let garder = |v: Valeur| {
        objets::retenir(v);
        v
    };
    match fonction {
        Fonction::Filtrer => {
            let mut gardes = Tenues(Vec::new());
            for e in elements {
                if vrai(appeler(ctx, f, &[*e], ligne)?) {
                    gardes.0.push(garder(*e));
                }
            }
            Some(objets::liste(gardes.prendre()))
        }
        Fonction::Cartographier => {
            let mut resultats = Tenues(Vec::with_capacity(elements.len()));
            for e in elements {
                resultats.0.push(appeler(ctx, f, &[*e], ligne)?);
            }
            Some(objets::liste(resultats.prendre()))
        }
        Fonction::Reduire => {
            let (mut acc, suite) = match args.get(2) {
                Some(depart) => (garder(*depart), elements),
                None => match elements.split_first() {
                    Some((premier, suite)) => (garder(*premier), suite),
                    None => {
                        services::lever_a_la_ligne(ctx, "reduire(): liste vide.".into(), ligne);
                        return None;
                    }
                },
            };
            for e in suite {
                let r = appeler(ctx, f, &[acc, *e], ligne);
                objets::relacher(acc);
                acc = r?;
            }
            Some(acc)
        }
        Fonction::Partition => {
            let (mut oui, mut non) = (Tenues(Vec::new()), Tenues(Vec::new()));
            for e in elements {
                if vrai(appeler(ctx, f, &[*e], ligne)?) {
                    oui.0.push(garder(*e));
                } else {
                    non.0.push(garder(*e));
                }
            }
            Some(objets::liste(vec![objets::liste(oui.prendre()), objets::liste(non.prendre())]))
        }
        Fonction::PrendreTantQue => {
            let mut pris = Tenues(Vec::new());
            for e in elements {
                if !vrai(appeler(ctx, f, &[*e], ligne)?) {
                    break;
                }
                pris.0.push(garder(*e));
            }
            Some(objets::liste(pris.prendre()))
        }
        Fonction::CompterSi => {
            let mut n = 0i64;
            for e in elements {
                if vrai(appeler(ctx, f, &[*e], ligne)?) {
                    n += 1;
                }
            }
            Some(valeur::entier(n))
        }
        Fonction::Tout | Fonction::Aucun | Fonction::Certains => {
            // Sans fonction : la vérité des éléments eux-mêmes.
            let test = |e: Valeur| -> Option<bool> {
                if avec_fonction {
                    appeler(ctx, f, &[e], ligne).map(|r| vrai(r))
                } else {
                    Some(vue(e).vrai())
                }
            };
            // `tout` s'arrête au premier faux, `aucun` et `certains` au premier vrai.
            let cherche = fonction != Fonction::Tout;
            for e in elements {
                if test(*e)? == cherche {
                    return Some(valeur::booleen(fonction == Fonction::Certains));
                }
            }
            Some(valeur::booleen(fonction != Fonction::Certains))
        }
        Fonction::GrouperPar => {
            let mut groupes: IndexMap<String, Tenues> = IndexMap::new();
            for e in elements {
                let r = appeler(ctx, f, &[*e], ligne)?;
                let cle = vue(r).afficher();
                objets::relacher(r);
                groupes.entry(cle).or_insert_with(|| Tenues(Vec::new())).0.push(garder(*e));
            }
            let entrees = groupes.into_iter().map(|(k, v)| (k, objets::liste(v.prendre()))).collect();
            Some(objets::dict(entrees))
        }
        Fonction::TrierPar => {
            let mut paires: Vec<(Valeur, Valeur)> = Vec::with_capacity(elements.len());
            // Les clés calculées : relâchées à la fin.
            let mut cles = Tenues(Vec::with_capacity(elements.len()));
            for e in elements {
                let cle = appeler(ctx, f, &[*e], ligne)?;
                cles.0.push(cle);
                paires.push((cle, *e));
            }
            // Clés incomparables : l'erreur de « < », comme `trier`.
            let triees = match fari_commun::tri::trier(paires, &mut |(a, _): &(Valeur, Valeur), (b, _): &(Valeur, Valeur)| {
                operations::inferieur(vue(*a), vue(*b))
            }) {
                Ok(t) => t,
                Err(m) => {
                    services::lever_a_la_ligne(ctx, m, ligne);
                    return None;
                }
            };
            let inverse = args.get(2).is_some_and(|v| vue(*v).vrai());
            let mut resultat: Vec<Valeur> = triees.into_iter().map(|(_, e)| garder(e)).collect();
            if inverse {
                resultat.reverse();
            }
            Some(objets::liste(resultat))
        }
        _ => unreachable!("prédéfinie {fonction:?} hors des fonctionnelles"),
    }
}
