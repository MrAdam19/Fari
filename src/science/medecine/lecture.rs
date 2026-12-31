//! Médecine : lecture stricte des données (unités, effectifs, proportions)
//! et mise en forme des résultats, communes à toutes les fonctions.

use super::calculs::Mesure;
use crate::error::FariResult;
use crate::musique::api::Noms;
use crate::musique::valeur::montrer;
pub(super) use crate::science::grandeur::arrondi_sig;
use crate::science::grandeur::{self, fmt_nombre, nature_ou_dim, Grandeur, R};
use crate::science::unite::{self, Unite};
use crate::science::{en_grandeur, err, g_toujours, g_v, normaliser};
use crate::value::{FariDict, FariList, Value, Verrou as _};

// ─── Résultats ───────────────────────────────────────────────────────────

pub(super) fn r<T>(x: R<T>) -> FariResult<T> {
    x.map_err(err)
}

pub(super) fn u(t: &str) -> Unite {
    unite::lire(t).unwrap_or_default()
}

pub(super) fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict::nouveau(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

pub(super) fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList::nouvelle(v))
}

/// Grandeur calculée, débarrassée du bruit d'arrondi (12 chiffres).
pub(super) fn resultat(g: Grandeur) -> Value {
    g_v(Grandeur { v: arrondi_sig(g.v, 12), ..g })
}

/// Fraction en %, à quatre chiffres ; davantage près de 100 %, pour que
/// 99.998 % ne s'affiche pas « 100.0 % ».
pub(super) fn pourcent(fraction: &Grandeur) -> FariResult<Value> {
    let mut g = r(fraction.convertir(&u("%")))?;
    let reste = 100.0 - g.v;
    let de_plus = if reste > 0.0 && reste < 1.0 { (-reste.log10()).ceil().clamp(1.0, 11.0) as u8 - 1 } else { 0 };
    g.chiffres = Some(4 + de_plus);
    Ok(g_toujours(g))
}

pub(super) fn pourcent_de(fraction: f64) -> FariResult<Value> {
    pourcent(&Grandeur::nombre(fraction))
}

pub(super) fn pourcents((bas, haut): (f64, f64)) -> FariResult<Value> {
    Ok(liste(vec![pourcent_de(bas)?, pourcent_de(haut)?]))
}

/// Rapport (risque relatif, rapport de cotes) à six chiffres.
pub(super) fn rapport(x: f64) -> Value {
    Value::Float(arrondi_sig(x, 6))
}

/// Nombre à six chiffres. Sous 0.0001, une grandeur sans unité : un réel
/// s'affiche avec dix décimales, et 7.8×10⁻²² deviendrait « 0.0 ».
pub(super) fn reel(x: f64) -> Value {
    if x == 0.0 || x.abs() >= 1e-4 {
        return rapport(x);
    }
    g_toujours(Grandeur::new(arrondi_sig(x, 6), Unite::default()))
}

/// Valeur p.
pub(super) fn probabilite(p: f64) -> Value {
    reel(p)
}

/// Valeur et intervalle d'une mesure (`nul` s'ils n'existent pas) ; la raison
/// va dans `indefinis`.
pub(super) fn mesure(m: Mesure, indefinis: &mut Vec<Value>) -> (Value, Value) {
    indefinis.extend(m.raison.map(Value::Str));
    (m.valeur.map_or(Value::Null, rapport), m.intervalle.map_or(Value::Null, |(l, h)| liste(vec![rapport(l), rapport(h)])))
}

// ─── Lecture des données ─────────────────────────────────────────────────

/// Refuse un argument en trop plutôt que de l'ignorer.
pub(super) fn au_plus(a: &[Value], n: usize, usage: &str) -> FariResult<()> {
    match a.get(n) {
        Some(v) => Err(err(format!("argument en trop : {} — {usage}", montrer(v)))),
        None => Ok(()),
    }
}

/// Valeurs nommées d'un dictionnaire, dans l'ordre de `noms` : un nom
/// inconnu ou donné deux fois est une erreur, un nom absent vaut `None`.
pub(super) fn champs(v: Option<&Value>, quoi: &str, usage: &str, noms: Noms) -> FariResult<Vec<Option<Value>>> {
    let Some(Value::Dict(d)) = v else {
        let recu = v.map_or("rien".to_string(), montrer);
        return Err(err(format!("{quoi} : données nommées attendues, reçu {recu} — {usage}")));
    };
    let mut lus: Vec<Option<Value>> = vec![None; noms.len()];
    for (cle, valeur) in d.0.verrou().iter() {
        let n = normaliser(cle);
        let Some(i) = noms.iter().position(|s| s.contains(&n.as_str())) else {
            let principaux: Vec<&str> = noms.iter().map(|s| s[0]).collect();
            let mut e = err(format!("{quoi} : « {cle} » inconnu — attendu : {}", principaux.join(", ")));
            if let Some(p) = crate::error::suggest(&n, principaux.iter().copied()) {
                e = e.with_hint(p);
            }
            return Err(e);
        };
        if lus[i].replace(valeur.clone()).is_some() {
            return Err(err(format!("{quoi} : « {} » donné deux fois", noms[i][0])));
        }
    }
    Ok(lus)
}

/// Comme `champs`, mais tout est obligatoire.
pub(super) fn champs_requis(v: Option<&Value>, quoi: &str, usage: &str, noms: Noms) -> FariResult<Vec<Value>> {
    let lus = champs(v, quoi, usage, noms)?;
    lus.into_iter().zip(noms).map(|(x, n)| match x {
        Some(x) if !matches!(x, Value::Null) => Ok(x),
        _ => Err(err(format!("{quoi} : « {} » manque — {usage}", n[0]))),
    }).collect()
}

/// Plus grand effectif accepté : au-delà de l'humanité entière.
pub(super) const EFFECTIF_MAX: f64 = 1e10;

/// Nombre de personnes ou de cas : entier, positif ou nul, sans unité.
pub(super) fn effectif(v: &Value, quoi: &str, nom: &str) -> FariResult<f64> {
    let refuse = |pourquoi: &str| Err(err(format!("{quoi} : « {nom} » : {pourquoi}, reçu {}", montrer(v))));
    let x = match v {
        Value::Int(n) => *n as f64,
        Value::Float(x) => *x,
        Value::Grand(_) | Value::Fraction(_) => v.to_number().unwrap_or(f64::NAN),
        Value::Science(_) if en_grandeur(v).is_some() => return refuse("un effectif s'écrit sans unité ni incertitude"),
        _ => return refuse("effectif attendu (nombre entier)"),
    };
    if x < 0.0 {
        return refuse("un effectif ne peut pas être négatif");
    }
    if !x.is_finite() || x.fract() != 0.0 {
        return refuse("un effectif est un nombre entier");
    }
    if x > EFFECTIF_MAX {
        return refuse("effectif trop grand (plus de 10 milliards)");
    }
    Ok(x)
}

/// Probabilité : nombre de 0 à 1, ou pourcentage.
pub(super) fn proportion(v: &Value, quoi: &str, nom: &str) -> FariResult<Grandeur> {
    let g = match v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    };
    let Some(g) = g else {
        return Err(err(format!("{quoi} : « {nom} » : proportion attendue (0.9 ou 90 %), reçu {}", montrer(v))));
    };
    if g.unite.a_des_angles() || !g.dim().est_nulle() {
        return Err(err(format!("{quoi} : « {nom} » : proportion attendue (0.9 ou 90 %), reçu {}", g.afficher())));
    }
    let p = r(grandeur::sans_unite(&g))?;
    if !(0.0..=1.0).contains(&p.v) {
        let aide = if g.unite.est_vide() && p.v > 1.0 && p.v <= 100.0 {
            format!(" — écrire {0} % ou {1}", fmt_nombre(p.v), fmt_nombre(p.v / 100.0))
        } else {
            String::new()
        };
        return Err(err(format!("{quoi} : « {nom} » : une proportion va de 0 à 1 (0 à 100 %), reçu {}{aide}", g.afficher())));
    }
    Ok(p)
}

/// Options nommées, toutes facultatives.
pub(super) fn options(v: Option<&Value>, quoi: &str, usage: &str, noms: Noms) -> FariResult<Vec<Option<Value>>> {
    match v {
        None => Ok(vec![None; noms.len()]),
        Some(_) => champs(v, quoi, usage, noms),
    }
}

pub(super) const NIVEAU: &[&str] = &["niveau", "confiance"];

/// Niveau de confiance seul en option : `{"niveau": 0.9}`, 95 % sinon.
pub(super) fn niveau(v: Option<&Value>, quoi: &str) -> FariResult<f64> {
    niveau_lu(options(v, quoi, "{\"niveau\": 0.95}", &[NIVEAU])?[0].as_ref(), quoi)
}

pub(super) fn niveau_lu(v: Option<&Value>, quoi: &str) -> FariResult<f64> {
    let Some(x) = v else { return Ok(0.95) };
    let p = proportion(x, quoi, "niveau")?;
    if !p.inc.is_empty() || p.v <= 0.0 || p.v >= 1.0 {
        return Err(err(format!("{quoi} : « niveau » : entre 0 et 1, bornes exclues (0.95 ou 95 %), reçu {}", montrer(x))));
    }
    Ok(p.v)
}

pub(super) fn niveau_v(n: f64) -> Value {
    g_toujours(Grandeur::new(arrondi_sig(100.0 * n, 12), u("%")))
}

/// Grandeur attendue en argument, avec des bornes larges dont le seul but
/// est d'attraper une erreur d'unité.
pub(super) struct Attendue {
    /// « la taille »
    pub(super) nom: &'static str,
    /// « 1.75 m ou 175 cm »
    pub(super) exemple: &'static str,
    /// Unité des bornes et du calcul.
    pub(super) unite: &'static str,
    pub(super) min: f64,
    pub(super) max: f64,
    /// Unités à proposer quand la valeur sort des bornes.
    pub(super) voisines: &'static [&'static str],
}

impl Attendue {
    pub(super) fn lire(&self, v: Option<&Value>, quoi: &str) -> FariResult<Grandeur> {
        let (nom, exemple) = (self.nom, self.exemple);
        let g = match v {
            Some(Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_)) => v.and_then(en_grandeur),
            _ => None,
        };
        let Some(g) = g else {
            return Err(err(format!("{quoi} : {nom} s'écrit avec son unité ({exemple}), reçu {}", v.map_or("rien".into(), montrer))));
        };
        if g.unite.est_vide() {
            return Err(err(format!("{quoi} : {nom} s'écrit avec son unité ({exemple}), reçu {} sans unité", g.afficher())));
        }
        let cible = u(self.unite);
        // Des tours ou des becquerels ont la dimension d'une fréquence, sans
        // compter des battements.
        let autre_sens = g.unite.a_des_angles() || g.unite.parts.iter().any(|(s, _)| matches!(unite::DEFS[s.def].sym, "Bq" | "Ci"));
        if g.dim() != cible.dim() || autre_sens {
            return Err(err(format!("{quoi} : {nom} attend une unité comme {exemple}, reçu {} ({})", g.afficher(), nature_ou_dim(&g.dim()))));
        }
        let c = r(g.convertir(&cible))?;
        // Tolérance : une borne convertie d'une autre unité reste acceptée
        // (mais rien de négatif quand la borne est 0).
        let marge = |borne: f64| 1e-9 * borne.abs();
        if !c.v.is_finite() || c.v < self.min - marge(self.min) || c.v > self.max + marge(self.max) {
            let voisine = self.voisines.iter().find_map(|t| {
                let autre = Grandeur::new(g.v, u(t));
                let x = autre.convertir(&cible).ok()?.v;
                (autre.unite != g.unite && x >= self.min && x <= self.max && x != 0.0).then(|| autre.afficher())
            });
            let aide = voisine.map_or("vérifier la valeur et son unité".to_string(), |t| format!("vérifier l'unité ({t} ?)"));
            let borne = |x: f64| Grandeur::new(x, cible.clone()).afficher();
            return Err(err(format!("{quoi} : {} hors des bornes acceptées pour {nom} ({} à {}) — {aide}", g.afficher(), borne(self.min), borne(self.max))));
        }
        Ok(g.brute())
    }
}

/// Valeur citée dans une erreur, sans dérouler une longue liste.
fn bref(v: &Value) -> String {
    let s = montrer(v);
    if s.chars().count() <= 60 { s } else { s.chars().take(57).collect::<String>() + "…" }
}

/// Éléments d'une liste (ou d'un vecteur), non vide et sans case vide.
pub(super) fn elements(v: Option<&Value>, quoi: &str, nom: &str) -> FariResult<Vec<Value>> {
    let Some(e) = v.and_then(crate::maths::elements) else {
        return Err(err(format!("{quoi} : {nom} : liste attendue, reçu {}", v.map_or("rien".into(), bref))));
    };
    if e.is_empty() {
        return Err(err(format!("{quoi} : {nom} : liste vide")));
    }
    if let Some(i) = e.iter().position(|x| matches!(x, Value::Null)) {
        return Err(err(format!("{quoi} : {nom} : la valeur {} manque (nul) — la retirer soi-même : rien n'est écarté en silence", i + 1)));
    }
    Ok(e)
}

/// Mesures d'une liste, converties dans l'unité de `modele` (ou de la
/// première). Toutes ont une unité, ou aucune.
pub(super) fn serie(v: Option<&Value>, quoi: &str, nom: &str, modele: Option<&Grandeur>) -> FariResult<Vec<Grandeur>> {
    let mut serie: Vec<Grandeur> = Vec::new();
    for (i, x) in elements(v, quoi, nom)?.iter().enumerate() {
        let ici = format!("{quoi} : {nom}, valeur {}", i + 1);
        let g = match x {
            Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(x),
            _ => None,
        };
        let Some(g) = g else { return Err(err(format!("{ici} : mesure attendue (nombre ou grandeur), reçu {}", bref(x)))) };
        if !g.inc.is_empty() {
            return Err(err(format!("{ici} : mesure sans incertitude attendue, reçu {}", g.afficher())));
        }
        if !g.v.is_finite() {
            return Err(err(format!("{ici} : nombre fini attendu, reçu {}", g.afficher())));
        }
        let g = match modele.or(serie.first()) {
            None => g,
            Some(m) if m.unite.est_vide() != g.unite.est_vide() => {
                let (avec, sans) = if g.unite.est_vide() { (m, &g) } else { (&g, m) };
                return Err(err(format!("{ici} : {} a une unité et {} n'en a pas — la même sorte d'unité partout, ou aucune", avec.afficher(), sans.afficher())));
            }
            Some(m) => g.convertir(&m.unite).map_err(|e| err(format!("{ici} : {e}")))?,
        };
        serie.push(g);
    }
    Ok(serie)
}

pub(super) fn nombres(serie: &[Grandeur]) -> Vec<f64> {
    serie.iter().map(|g| g.v).collect()
}

/// Intervalle arrêté aux valeurs possibles ; le dépassement est dit dans
/// `remarques`, jamais corrigé en silence.
pub(super) fn borner((bas, haut): (f64, f64), (min, max): (f64, f64), quoi: &str, remarques: &mut Vec<Value>) -> (f64, f64) {
    for (x, limite, borne) in [(bas, min, "basse"), (haut, max, "haute")] {
        if (borne == "basse" && x < limite) || (borne == "haute" && x > limite) {
            remarques.push(Value::Str(format!("borne {borne} de l'intervalle {quoi} arrêtée à {} : le calcul donne {}, une valeur impossible — échantillon trop petit ou valeur trop proche de la limite pour cette méthode", fmt_nombre(limite), fmt_nombre(arrondi_sig(x, 4)))));
        }
    }
    (bas.max(min), haut.min(max))
}

/// Grandeur calculée, affichée avec `n` chiffres (sauf si une incertitude
/// les fixe) ; la valeur garde ses douze chiffres.
pub(super) fn chiffres(g: Grandeur, n: u8) -> Value {
    g_toujours(Grandeur { v: arrondi_sig(g.v, 12), chiffres: Some(n), ..g })
}

/// Grandeur citée dans une remarque : quatre chiffres, sans incertitude.
pub(super) fn cite(g: &Grandeur) -> String {
    Grandeur { v: arrondi_sig(g.v, 4), inc: Vec::new(), chiffres: Some(4), ..g.clone() }.afficher()
}

/// Résultat sans unité : un nombre à six chiffres, ou une mesure si une
/// incertitude l'accompagne.
pub(super) fn nombre(g: Grandeur) -> Value {
    if g.inc.is_empty() { reel(g.v) } else { resultat(g) }
}

/// Écart d'une mesure à une autre, à quatre chiffres, dans l'unité des
/// écarts (des °C se comparent en K).
pub(super) fn court(x: f64, unite: &Unite) -> Value {
    chiffres(Grandeur::new(x, unite.clone()), 4)
}

/// Unité de la différence de deux mesures d'une série.
pub(super) fn unite_ecart(serie: &[Grandeur]) -> FariResult<Unite> {
    Ok(r(grandeur::ajouter(&serie[0], &serie[0], -1.0))?.unite)
}

/// Tableau d'effectifs, ligne par ligne : au moins 2 × 2, sans trou. `carre` :
/// les mêmes catégories en lignes et en colonnes.
pub(super) fn tableau(v: &Value, quoi: &str, carre: bool) -> FariResult<Vec<Vec<f64>>> {
    let lignes: Vec<Vec<Value>> = match v {
        Value::Matrice(m) => m.0.verrou().lignes(),
        _ => elements(Some(v), quoi, "tableau")?.iter().enumerate().map(|(i, l)| elements(Some(l), quoi, &format!("ligne {}", i + 1))).collect::<FariResult<_>>()?,
    };
    let (l, c) = (lignes.len(), lignes[0].len());
    let refuse = |attendu: &str| {
        let tailles: Vec<String> = lignes.iter().map(|l| l.len().to_string()).collect();
        Err(err(format!("{quoi} : {attendu}, reçu {l} ligne(s) de {} case(s)", tailles.join(", "))))
    };
    if carre && (l < 2 || lignes.iter().any(|x| x.len() != l)) {
        return refuse("tableau carré attendu (au moins 2 catégories, les mêmes pour les deux juges)");
    }
    if lignes.iter().any(|x| x.len() != c) {
        return refuse("tableau attendu, avec des lignes de même longueur");
    }
    if l < 2 || c < 2 {
        return refuse("tableau attendu, avec au moins 2 lignes et 2 colonnes");
    }
    lignes.iter().enumerate().map(|(i, l)| l.iter().enumerate().map(|(j, x)| effectif(x, quoi, &format!("ligne {}, colonne {}", i + 1, j + 1))).collect()).collect()
}

/// Un groupe de données : son nom (ou son numéro), le même pour un message
/// d'erreur, et ce qui a été donné.
pub(super) type Brut = (Value, String, Value);

/// Groupes nommés (`{"A": …, "B": …}`) ou non (`[…, …]`).
pub(super) fn groupes_bruts(v: Option<&Value>, quoi: &str, usage: &str) -> FariResult<Vec<Brut>> {
    let bruts: Vec<Brut> = match v {
        Some(Value::Dict(d)) => d.0.verrou().iter().map(|(k, x)| (Value::Str(k.to_string()), format!("groupe « {k} »"), x.clone())).collect(),
        Some(l @ (Value::List(_) | Value::Matrice(_))) => elements(Some(l), quoi, "groupes")?.into_iter().enumerate().map(|(i, x)| (Value::Int(i as i64 + 1), format!("groupe {}", i + 1), x)).collect(),
        _ => return Err(err(format!("{quoi} : groupes attendus, reçu {} — {usage}", v.map_or("rien".into(), montrer)))),
    };
    Ok(bruts)
}

// ─── Calcul sur des grandeurs : l'incertitude suit ───────────────────────

pub(super) fn plus(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::ajouter(a, b, 1.0))
}

pub(super) fn moins(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::ajouter(a, b, -1.0))
}

pub(super) fn fois(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::multiplier(a, b))
}

pub(super) fn sur(a: &Grandeur, b: &Grandeur) -> FariResult<Grandeur> {
    r(grandeur::diviser(a, b))
}

/// f(a), avec la dérivée qui porte l'incertitude.
pub(super) fn image(a: &Grandeur, f: fn(f64) -> f64, df: fn(f64) -> f64) -> FariResult<Grandeur> {
    r(grandeur::fonction(a, f, df))
}

pub(super) fn en(g: &Grandeur, unite: &str) -> FariResult<Grandeur> {
    r(g.convertir(&u(unite)))
}

/// La valeur dans une unité, comme un simple nombre : c'est ce que
/// demandent les formules ajustées sur des mesures.
pub(super) fn nombre_en(g: &Grandeur, unite: &str) -> FariResult<Grandeur> {
    Ok(Grandeur { unite: Unite::default(), ..en(g, unite)? })
}

// ─── Options de physiologie ──────────────────────────────────────────────

/// Option présente et non nulle.
pub(super) fn donnee(v: &mut Option<Value>) -> Option<Value> {
    v.take().filter(|v| !matches!(v, Value::Null))
}

/// Une grandeur de cette nature ?
pub(super) fn est(v: Option<&Value>, a: &Attendue) -> bool {
    v.and_then(en_grandeur).is_some_and(|g| g.dim() == u(a.unite).dim())
}

/// Grandeur facultative, sans valeur par défaut.
pub(super) fn lue(v: &mut Option<Value>, attendue: &Attendue, quoi: &str) -> FariResult<Option<Grandeur>> {
    donnee(v).map(|v| attendue.lire(Some(&v), quoi)).transpose()
}

/// Grandeur facultative ; `defaut` est dans l'unité de `attendue`.
pub(super) fn ou_defaut(v: &mut Option<Value>, attendue: &Attendue, defaut: f64, quoi: &str) -> FariResult<Grandeur> {
    match donnee(v) {
        None => Ok(Grandeur::new(defaut, u(attendue.unite))),
        Some(v) => attendue.lire(Some(&v), quoi),
    }
}

/// Nombre facultatif, sans unité et entre deux bornes (pH, quotient).
pub(super) fn nombre_ou(v: &mut Option<Value>, nom: &str, defaut: f64, (min, max): (f64, f64), quoi: &str) -> FariResult<Grandeur> {
    let Some(v) = donnee(v) else { return Ok(Grandeur::nombre(defaut)) };
    let g = match &v {
        Value::Int(_) | Value::Float(_) | Value::Grand(_) | Value::Fraction(_) | Value::Science(_) => en_grandeur(&v),
        _ => None,
    };
    match g {
        Some(g) if g.unite.est_vide() && (min..=max).contains(&g.v) => Ok(g.brute()),
        _ => Err(err(format!("{quoi} : {nom} : nombre sans unité de {min} à {max} attendu, reçu {}", montrer(&v)))),
    }
}

/// Angle de 0° à 180°, en radians. `60°` est un nombre de radians dans Fari ;
/// `60` tout court est refusé, car c'est presque toujours un degré oublié.
pub(super) fn angle(v: &Value, quoi: &str) -> FariResult<Grandeur> {
    let refuse = |pourquoi: String| Err(err(format!("{quoi} : « angle » : {pourquoi}")));
    let g = match v {
        Value::Int(n) if *n != 0 => return refuse(format!("un angle s'écrit avec son unité ({n}° ou 1.05 rad), reçu {n} sans unité")),
        Value::Int(_) | Value::Float(_) | Value::Fraction(_) | Value::Sym(_) | Value::Science(_) => en_grandeur(v),
        _ => None,
    };
    let radians = g.and_then(|g| if g.unite.est_vide() { Some(g) } else if g.unite.a_des_angles() { nombre_en(&g, "rad").ok() } else { None });
    let Some(x) = radians else { return refuse(format!("angle attendu (60° ou 1.05 rad), reçu {}", montrer(v))) };
    if !(-1e-12..=std::f64::consts::PI + 1e-12).contains(&x.v) {
        let oubli = matches!(v, Value::Float(_)) && (0.0..=180.0).contains(&x.v);
        let aide = if oubli { format!(" — un nombre sans unité est en radians : écrire {}°", fmt_nombre(x.v)) } else { String::new() };
        return refuse(format!("de 0° à 180° attendu, reçu {}°{aide}", fmt_nombre(arrondi_sig(x.v.to_degrees(), 6))));
    }
    Ok(x.brute())
}

/// Rang du mot choisi parmi `mots` ; le premier si rien n'est écrit.
pub(super) fn choix(v: &mut Option<Value>, nom: &str, mots: &[&str], quoi: &str) -> FariResult<usize> {
    let Some(v) = donnee(v) else { return Ok(0) };
    let rang = match &v {
        Value::Str(s) => mots.iter().position(|m| *m == normaliser(s)),
        _ => None,
    };
    rang.ok_or_else(|| err(format!("{quoi} : « {nom} » : {} attendu, reçu {}", mots.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(" ou "), montrer(&v))))
}
