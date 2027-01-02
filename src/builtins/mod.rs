use crate::value::Verrou as _;
pub mod math;
pub mod text;
pub mod encodage;
pub mod format;
pub mod html;
mod entites_html;
pub mod io;
pub mod algo;
pub mod system;
pub mod chiffrement;
pub mod methods;
pub mod navigator;
pub mod net;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

pub fn call(interp: &mut Interpreter, name: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Mathématiques (nombres exacts, symbolique, matrices, courbes…) : avant
    // les fonctions plus anciennes de même nom, quand elles s'appliquent.
    // Musique (notes, accords, morceaux, jouer…) : avant les mathématiques
    // (« intervalle », « degre », « transposer » y ont un autre sens).
    // Science (grandeurs avec unités, incertitudes, constantes) : avant la
    // musique et les mathématiques, mais seulement pour ses propres valeurs
    // quand le nom existe déjà (`racine(16 m²)`, `moyenne([1 m, 2 m])`).
    if let Some(r) = crate::science::intercepter(interp, name, &args, line) { return r; }
    if let Some(r) = crate::musique::intercepter(interp, name, &args, line) { return r; }
    if let Some(r) = crate::maths::intercepter(interp, name, &args, line) { return r; }
    // ── I/O ───────────────────────────────────────────────────────────
    match name {
        "entree" | "saisir" => io::builtin_entree(args, line),
        "dist" | "dire" | "afficher" | "imprimer" | "ecrire_ecran" => {
            let mut parts = Vec::with_capacity(args.len());
            for a in &args { parts.push(interp.display_value(a)); }
            crate::interpreter::ecrire_ligne(&parts.join(" "))?;
            Ok(Value::Null)
        }
        "dire_err" => {
            for a in &args { eprint!("{}", a.to_display()); }
            eprintln!();
            Ok(Value::Null)
        }
        "ecrire" => io::builtin_ecrire(args, line),
        "lire" | "lire_fichier" => io::builtin_lire_fichier(args, line),
        "ajouter_fichier" | "ajouter_a" => io::builtin_ajouter_fichier(args, line),
        "existe" | "existe_fichier" | "chemin_existe" | "chemin_est_fichier" => io::builtin_existe(args, line),
        "chemin_est_dossier" => io::builtin_est_dossier(args, line),
        "supprimer_fichier" => io::builtin_supprimer_fichier(args, line),
        "supprimer_dossier" => io::builtin_supprimer_dossier(args, line),
        "lister_dossier" | "chemin_lister" => io::builtin_lister_dossier(args, line),
        "chemin_lister_recursif" => io::builtin_lister_recursif(args, line),
        "creer_dossier" | "chemin_creer_dossier" | "creer_chemin" => io::builtin_creer_dossier(args, line),
        "copier_fichier" => io::builtin_copier_fichier(args, line),
        "deplacer" | "chemin_renommer" => io::builtin_deplacer(args, line),
        "taille_fichier" | "chemin_taille" => io::builtin_taille_fichier(args, line),
        "taille_dossier" => io::builtin_taille_dossier(args, line),
        "espace_disque" => io::builtin_espace_disque(args, line),
        "chemin_joindre" => io::builtin_chemin_joindre(args, line),
        "chemin_parent" => io::builtin_chemin_parent(args, line),
        "chemin_nom" => io::builtin_chemin_nom(args, line),
        "chemin_extension" => io::builtin_chemin_extension(args, line),
        "chemin_sans_extension" => io::builtin_chemin_sans_extension(args, line),
        "chemin_absolu" => io::builtin_chemin_absolu(args, line),
        "chemin_courant" => io::builtin_chemin_courant(args, line),
        "lire_octets" => io::builtin_lire_octets(args, line),
        "ecrire_octets" => io::builtin_ecrire_octets(args, line),
        "lire_csv" => io::builtin_lire_csv(args, line),
        "ecrire_csv" => io::builtin_ecrire_csv(args, line),
        "lire_json" | "depuis_json" => io::builtin_lire_json(args, line),
        "ecrire_json" | "vers_json" => io::builtin_ecrire_json(args, line),
        "json_analyser" | "json_parser" => io::builtin_json_analyser(args, line),
        "json_texte" | "json_dumps" | "json_chaine" => io::builtin_json_texte(args, line),
        "valider_json" => io::builtin_valider_json(args, line),
        "lire_yaml" | "yaml_depuis_chaine" => io::builtin_lire_yaml(args, line),
        "ecrire_yaml" | "yaml_vers_chaine" | "yaml_vers_texte" => io::builtin_ecrire_yaml(args, line),
        "lire_xml" | "xml_analyser" | "xml_analyser_fichier" => io::builtin_lire_xml(args, line),
        "creer_xml" | "xml_construire" | "xml_depuis_chaine" => io::builtin_creer_xml(args, line),
        "xml_vers_chaine" | "xml_vers_texte" => io::builtin_xml_vers_chaine(args, line),
        "compresser_gzip" => io::builtin_compresser_gzip(args, line),
        "decompresser_gzip" => io::builtin_decompresser_gzip(args, line),
        "creer_zip" => io::builtin_creer_zip(args, line),
        "extraire_zip" => io::builtin_extraire_zip(args, line),
        "lister_zip" => io::builtin_lister_zip(args, line),
        "http_get" => io::builtin_http_get(args, line),
        "telecharger" => io::builtin_telecharger(args, line),
        "telecharger_octets" => io::builtin_telecharger_octets(args, line),
        "http_post" | "envoyer" => io::builtin_http_post(args, line),
        "telecharger_json" => io::builtin_telecharger_json(args, line),
        "ouvrir_bd" => io::builtin_ouvrir_bd(interp, args, line),
        "fermer_bd" => io::builtin_fermer_bd(interp, args, line),
        "executer_sql" => io::builtin_executer_sql(interp, args, line),
        "requete_sql" => io::builtin_requete_sql(interp, args, line),
        "requete_une_sql" => io::builtin_requete_une_sql(interp, args, line),
        "config_creer" => io::builtin_config_creer(args, line),
        "config_charger" | "lire_config" => io::builtin_config_charger(args, line),
        "config_sauvegarder" | "ecrire_config" => io::builtin_config_sauvegarder(args, line),
        "config_definir" => io::builtin_config_definir(args, line),
        "config_obtenir" => io::builtin_config_obtenir(args, line),
        "config_clefs" | "config_cles" => io::builtin_config_clefs(name, args, line),

        // ── RÉSEAU (sockets bruts, au-delà du client HTTP) ──────────────────
        "connecter_tcp" => net::connecter_tcp(interp, args, line),
        "envoyer_tcp" => net::envoyer_tcp(interp, args, line),
        "recevoir_tcp" => net::recevoir_tcp(interp, args, line),
        "fermer_tcp" => net::fermer_tcp(interp, args, line),
        "ecouter_tcp" => net::ecouter_tcp(interp, args, line),
        "accepter_tcp" => net::accepter_tcp(interp, args, line),
        "fermer_ecoute_tcp" => net::fermer_ecoute_tcp(interp, args, line),
        "socket_udp" => net::socket_udp(interp, args, line),
        "envoyer_udp" => net::envoyer_udp(interp, args, line),
        "recevoir_udp" => net::recevoir_udp(interp, args, line),
        "fermer_udp" => net::fermer_udp(interp, args, line),

        // ── ACTIVITYPUB (serveur fédéré, un acteur par appel) ───────────────
        "ap_acteur_creer" => crate::activitypub::ap_acteur_creer(args, line),
        "ap_acteur_info" => crate::activitypub::ap_acteur_info(args, line),
        "ap_publier_note" => crate::activitypub::ap_publier_note(args, line),
        "ap_suivre" => crate::activitypub::ap_suivre(args, line),
        "ap_abonnes" => crate::activitypub::ap_abonnes(args, line),
        "ap_suivis" => crate::activitypub::ap_suivis(args, line),
        "ap_boite_reception" => crate::activitypub::ap_boite_reception(args, line),
        "ap_boite_envoi" => crate::activitypub::ap_boite_envoi(args, line),
        "ap_resoudre" => crate::activitypub::ap_resoudre(args, line),
        "ap_serveur_ecouter" => crate::activitypub::ap_serveur_ecouter(args, line),

        // ── GUI (tier 1 : boîtes de dialogue bloquantes ; tier 2 : fenêtre
        // réactive avec callbacks Fari — egui/eframe) ──────────────────────
        "gui_message" => crate::gui::gui_message(args, line),
        "gui_confirmer" => crate::gui::gui_confirmer(args, line),
        "gui_saisir" => crate::gui::gui_saisir(args, line),
        "gui_formulaire" => crate::gui::gui_formulaire(args, line),
        "gui_fenetre" => crate::gui::gui_fenetre(interp, args, line),

        // ── Agents IA (Claude Messages API, HTTP brut via crate::web) ─────────────
        "ia_demander" => crate::ia::ia_demander(args, line),
        "ia_agent" => crate::ia::ia_agent(interp, args, line),
        "ia_creer_agent" => crate::ia::ia_creer_agent(interp, args, line),
        "ia_envoyer" => crate::ia::ia_envoyer(interp, args, line),
        "ia_historique" => crate::ia::ia_historique(interp, args, line),
        "ia_fermer_agent" => crate::ia::ia_fermer_agent(interp, args, line),

        // ── MATH ──────────────────────────────────────────────────────
        "absolu" | "abs" => math::absolu(args, line),
        "arrondir" | "round" => math::arrondir(args, line),
        "plancher" | "floor" => math::plancher(args, line),
        "plafond" | "ceil" => math::plafond(args, line),
        "racine" | "sqrt" => math::racine(args, line),
        "puissance" | "pow" => math::puissance(args, line),
        "logarithme" | "log" | "log10" => math::logarithme(args, line),
        "ln" => math::ln(args, line),
        "log2" => math::log2(args, line),
        "sinus" | "sin" => math::sinus(args, line),
        "cosinus" | "cos" => math::cosinus(args, line),
        "tangente" | "tan" => math::tangente(args, line),
        "pi" => Ok(Value::Float(std::f64::consts::PI)),
        "e" => Ok(Value::Float(std::f64::consts::E)),
        "inf" => Ok(Value::Float(f64::INFINITY)),
        "pgcd" => math::pgcd(args, line),
        "ppcm" => math::ppcm(args, line),
        "signe" => math::signe(args, line),
        "clamp" => math::clamp(args, line),
        "modulo" => math::modulo_fn(args, line),
        "est_pair" => math::est_pair(args, line),
        "est_impair" => math::est_impair(args, line),
        "est_positif" => math::est_positif(args, line),
        "est_negatif" => math::est_negatif(args, line),
        "est_premier" => math::est_premier(args, line),
        "est_mersenne" => math::est_mersenne(args, line),
        "est_annee_bissextile" => math::est_annee_bissextile(args, line),
        "crible_eratosthene" => math::crible_eratosthene(args, line),
        "premiers_jusqua" | "premiers_jusque" => math::premiers_jusqua(args, line),
        "mersenne_premiers" => math::mersenne_premiers(args, line),
        "nombres_entre" => math::nombres_entre(args, line),
        "fibonacci_liste" => math::fibonacci_liste(args, line),
        "fibonacci_mod" => math::fibonacci_mod(args, line),
        "fibonacci_matriciel" => math::fibonacci_matriciel(args, line),
        "factorielle_math" | "factorielle" => math::factorielle(args, line),
        "binomial" => math::binomial(args, line),
        "euler_phi" => math::euler_phi(args, line),
        "jacobi_symbol" => math::jacobi_symbol(args, line),
        "mobius" => math::mobius(args, line),
        "karatsuba" => math::karatsuba(args, line),
        "bisection" | "bisection_racine" => math::bisection(args, line),
        "newton_raphson" => math::newton_raphson(interp, args, line),
        "integrale_numerique" => math::integrale_numerique(interp, args, line),
        "complexe_creer" | "nombre_complexe" => math::complexe_creer(args, line),
        "complexe_module" => math::complexe_module(args, line),
        "complexe_argument" => math::complexe_argument(args, line),
        "complexe_conjugue" => math::complexe_conjugue(args, line),
        "complexe_reel" => math::complexe_reel(args, line),
        "complexe_imaginaire" | "complexe_imag" => math::complexe_imaginaire(args, line),
        "complexe_depuis_polaire" => math::complexe_depuis_polaire(args, line),
        "complexe_polaire" => math::complexe_polaire(args, line),
        "fraction_creer" | "fraction" => math::fraction_creer(args, line),
        "fraction_num" | "fraction_numerateur" => math::fraction_num(args, line),
        "fraction_den" | "fraction_denominateur" => math::fraction_den(args, line),
        "fraction_ajouter" => math::fraction_ajouter(args, line),
        "fraction_soustraire" => math::fraction_soustraire(args, line),
        "fraction_multiplier_frac" => math::fraction_multiplier(args, line),
        "fraction_diviser" => math::fraction_diviser(args, line),
        "fraction_vers_decimal" | "fraction_nombre" => math::fraction_decimal(args, line),
        "fraction_chaine" | "fraction_texte" => math::fraction_chaine(args, line),
        "decimal" | "precision_decimale" => math::decimal_set_prec(args, line),
        "poly_creer" => math::poly_creer(args, line),
        "poly_evaluer" => math::poly_evaluer(args, line),
        "poly_deriver" => math::poly_deriver(args, line),
        "poly_ajouter" => math::poly_ajouter(args, line),
        "poly_multiplier" => math::poly_multiplier(args, line),
        "poly_racines" => math::poly_racines(args, line),
        "poly_vers_texte" => math::poly_vers_texte(args, line),

        // ── STATISTIQUES ──────────────────────────────────────────────
        "moyenne" => math::moyenne(args, line),
        "mediane" => math::mediane(args, line),
        "variance" => math::variance(args, line),
        "ecart_type" => math::ecart_type(args, line),
        "correlation" | "stat_correlation" => math::correlation(args, line),
        "covariance" | "stat_covariance" => math::covariance(args, line),
        "quartiles" | "stat_quantiles" => math::quartiles(args, line),
        "mode_stat" | "stat_mode" => math::mode_stat(args, line),
        "stat_modes" => math::stat_modes(args, line),
        "somme" => math::somme(args, line),
        "minimum" | "min" => math::minimum(args, line),
        "maximum" | "max" => math::maximum(args, line),
        "regression_lineaire_stat" | "stat_regression" => math::regression_lineaire(args, line),
        "stat_fmean" => math::stat_fmean(args, line),
        "stat_geometric_mean" => math::stat_geometric_mean(args, line),
        "stat_harmonic_mean" => math::stat_harmonic_mean(args, line),
        "test_hypothese" => math::test_hypothese(args, line),
        "softmax" => math::softmax(args, line),
        "normaliser" | "normaliser_vecteur" => math::normaliser(args, line),
        "similitude_cosinus" => math::similitude_cosinus(args, line),
        "produit_scalaire" | "hadamard" => math::produit_scalaire(args, line),
        "norme_matrice" => math::norme_matrice(args, line),

        // ── CONVERSIONS ───────────────────────────────────────────────
        "texte" | "str" | "en_chaine" | "chaine" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            // Respecte __texte__ pour les instances (cohérent avec dist)
            Ok(Value::Str(interp.display_value(&v)))
        }
        "entier" | "int" | "en_nombre" => math::conv_entier(args, line),
        "reel" | "float" => math::conv_reel(args, line),
        "bool_val" | "booleen" => {
            Ok(Value::Bool(args.into_iter().next().unwrap_or(Value::Null).is_truthy()))
        }
        "octets" | "vers_octets" => text::vers_octets(args, line),
        "octets_vers_texte" => text::octets_vers_texte(args, line),
        "liste" => math::conv_liste(args, line),
        "dict" | "dictionnaire" => Ok(Value::Dict(crate::value::FariDict::nouveau(indexmap::IndexMap::new()))),
        "en_binaire" | "bits_vers_binaire" => text::en_binaire(args, line),
        "en_hexadecimal" => text::en_hexadecimal(args, line),
        "en_octal" => text::en_octal(args, line),
        "depuis_binaire" | "depuis" if name == "depuis_binaire" => text::depuis_binaire(args, line),
        "depuis_hexadecimal" => text::depuis_hexadecimal(args, line),
        "depuis_octal" => text::depuis_octal(args, line),
        "depuis_binaire" => text::depuis_binaire(args, line),
        "formater_nombre" => text::formater_nombre(args, line),
        "formater_duree" | "duree" => text::formater_duree(args, line),
        "compter_bits" => text::compter_bits(args, line),

        // ── TYPES ─────────────────────────────────────────────────────
        "longueur" | "len" => {
            if let Some(Value::Instance(inst)) = args.first() {
                let class_name = inst.class_name.clone();
                if interp.find_method(&class_name, "__longueur__").is_some() {
                    let v = args.into_iter().next().unwrap();
                    return interp.call_instance_method(v, "__longueur__", vec![], line);
                }
            }
            math::longueur(args, line)
        }
        "type" | "type_de" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            let t = match &v {
                Value::Instance(inst) => inst.class_name.clone(),
                _ => v.type_name().to_string(),
            };
            Ok(Value::Str(t))
        }
        "infer_type" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            Ok(Value::Str(v.type_name().to_string()))
        }
        "est_neant" | "est_noient" | "est_null" => Ok(Value::Bool(matches!(args.first(), Some(Value::Null) | None))),
        "est_entier" => Ok(Value::Bool(matches!(args.first(), Some(Value::Int(_))))),
        "est_reel" => Ok(Value::Bool(matches!(args.first(), Some(Value::Float(_))))),
        "est_chaine" | "est_texte" => Ok(Value::Bool(matches!(args.first(), Some(Value::Str(_))))),
        "est_liste" => Ok(Value::Bool(matches!(args.first(), Some(Value::List(_))))),
        "est_dict" => Ok(Value::Bool(matches!(args.first(), Some(Value::Dict(_))))),
        "est_bool" => Ok(Value::Bool(matches!(args.first(), Some(Value::Bool(_))))),
        "est_archet" | "est_instance" => system::est_instance(interp, args, line),
        "est_savir" => Ok(Value::Bool(matches!(args.first(), Some(Value::Func(_))))),
        "type_asserter" | "type_verifier" => math::type_asserter(args, line),

        // ── CHAÎNES ───────────────────────────────────────────────────
        "majuscules" | "majuscule" => text::majuscules(args, line),
        "minuscules" | "minuscule" => text::minuscules(args, line),
        "capitaliser" => text::capitaliser(args, line),
        "joindre" => text::joindre(args, line),
        "diviser" | "split" | "diviser_motif" => text::diviser(args, line),
        "remplacer" | "remplacer_motif" => text::remplacer(args, line),
        "formater" | "format" => match args.as_slice() {
            // formater(x, ".2f") : mêmes formats que Python (voir format.rs).
            [v, Value::Str(spec), ..] => format::formater(v, spec, &mut |v| interp.display_value(v))
                .map(Value::Str).map_err(|e| FariError::at(e, line)),
            [_, autre, ..] => Err(FariError::at(format!("formater : le format est un texte (\".2f\", \">10\"…), pas {}", autre.type_name()), line)),
            _ => text::formater(args, line),
        },
        "ord" | "code_caractere" => text::ord(args, line),
        "chr" | "caractere" => text::chr(args, line),
        "contient" | "contient_texte" | "assaier_contient" if name.starts_with("assaier") => text::contient(args, line),
        "contient" | "contient_texte" => text::contient(args, line),
        "commence_par" => text::commence_par(args, line),
        "finit_par" => text::finit_par(args, line),
        "sous_chaine" => text::sous_chaine(args, line),
        "chercher" | "index_de" => text::chercher(args, line),
        "chercher_dernier" => text::chercher_dernier(args, line),
        "compter" => text::compter(args, line),
        "compter_mots" => text::compter_mots(args, line),
        "compter_caracteres" => text::compter_caracteres(args, line),
        "aligner_droite" => text::aligner_droite(args, line),
        "aligner_gauche" => text::aligner_gauche(args, line),
        "centrer_texte" | "centrer" => text::centrer_texte(args, line),
        "tronquer" | "texte_tronquer" => text::tronquer(args, line),
        "epurer" => text::epurer(args, line),
        "sans_accents" | "normaliser_texte" => text::sans_accents(args, line),
        "rot13" | "chiffre_cesar" => text::rot13_ou_cesar(args, line),
        "palindrome" => text::palindrome(args, line),
        "anagramme" => text::anagramme(args, line),
        "distance_levenshtein" => text::distance_levenshtein(args, line),
        "similarite_texte" | "diff_ratio" | "chercher_similaire" => text::similarite_texte(args, line),
        "encoder_html" => text::encoder_html(args, line),
        "decoder_html" => text::decoder_html(args, line),
        "encoder_url" => text::encoder_url(args, line),
        "decoder_url" => text::decoder_url(args, line),
        "markdown_vers_html_simple" => text::markdown_html(args, line),
        "texte_envelopper" | "envelopper_texte" => text::envelopper_texte(args, line),
        "texte_envelopper_lignes" | "envelopper_lignes" => text::envelopper_lignes(args, line),
        "texte_indenter" | "indenter_texte" => text::indenter(args, line),
        "texte_dedenter" | "dedenter_texte" | "dedenter" => text::dedenter(args, line),
        "titre" | "casse_titre" => text::titre(args, line),
        "supprimer_prefixe" => text::supprimer_prefixe(args, line),
        "supprimer_suffixe" => text::supprimer_suffixe(args, line),
        "est_lettres" | "est_chiffres" | "est_alphanumerique" | "est_espaces" | "est_majuscules" | "est_minuscules" |
        "est_ascii" => text::est_genre(name, args, line),
        "graphemes" => text::graphemes(args, line),
        "largeur_affichage" => text::largeur_affichage(args, line),
        "comparer_textes" => text::comparer_textes(args, line),
        "trier_alphabetique" => text::trier_alphabetique(args, line),
        "unicode_normaliser" => text::unicode_normaliser(args, line),
        "unicode_nom" => text::unicode_nom(args, line),
        "unicode_caractere" => text::unicode_caractere(args, line),
        "unicode_point" => text::unicode_point(args, line),
        "unicode_categorie" => text::unicode_categorie(args, line),
        "email_analyser" => text::email_analyser(args, line),
        "email_extraire_adresses" => text::email_extraire_adresses(args, line),
        "valider_carte_bancaire" => text::valider_carte_bancaire(args, line),

        // ── REGEX ─────────────────────────────────────────────────────
        "regex_chercher" | "regex_match" | "matcher" | "correspond" => text::regex_chercher(args, line),
        "regex_groupes" | "chercher_groupes" => text::regex_groupes(args, line),
        "regex_groupes_tous" | "chercher_tous_groupes" => text::regex_groupes_tous(args, line),
        "regex_trouver_tout" | "regex_findall" | "chercher_tout" => text::regex_findall(args, line),
        "regex_diviser" | "regex_split" => text::regex_diviser(args, line),
        "regex_remplacer" | "regex_sub" => text::regex_remplacer(interp, args, line),
        "regex_teste" | "correspond_motif" => text::regex_teste(args, line),
        "regex_groupes_nommes" | "chercher_groupes_nommes" => text::regex_groupes_nommes(args, line),

        // ── COLLECTIONS ───────────────────────────────────────────────
        "intervalle" | "portee" => algo::intervalle(args, line),
        "trier" | "sort" => {
            // If second arg is a key function, use trier_par
            if args.get(1).map(|v| matches!(v, Value::Func(_))).unwrap_or(false) {
                return algo::trier_par(interp, args, line);
            }
            algo::trier(args, line)
        }
        "trier_par" => algo::trier_par(interp, args, line),
        "trier_nombres" => algo::trier_nombres(args, line),
        "inverser" | "reverse" => algo::inverser(args, line),
        "aplatir" | "flatten" | "plat" => algo::aplatir(args, line),
        "unique" | "dedoublonner" => algo::unique(args, line),
        "enumerer" => algo::enumerer(args, line),
        "zip_listes" | "zip" | "compresser" => algo::zip_listes(args, line),
        "filtrer" => algo::filtrer(interp, args, line),
        "cartographier" | "mapper" | "appliquer" | "aplat_transformer" => algo::cartographier(interp, args, line),
        "reduire" => algo::reduire(interp, args, line),
        "partition" => algo::partition(interp, args, line),
        "ensemble" | "set" => algo::ensemble(args, line),
        "ensemble_ajouter" => algo::ensemble_ajouter(args, line),
        "ensemble_retirer" => algo::ensemble_retirer(args, line),
        "ensemble_contient" => algo::ensemble_contient(args, line),
        "ensemble_liste" => algo::ensemble_liste(args, line),
        "file_nouvelle" | "file" => Ok(Value::Queue(crate::value::FariQueue(
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()))))),
        "file_taille" => algo::file_taille(args, line),
        "file_vide" => algo::file_vide(args, line),
        "pile_nouvelle" | "pile" => Ok(Value::Stack(crate::value::FariStack(
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()))))),
        "pile_taille" => algo::pile_taille(args, line),
        "pile_vide" => algo::pile_vide(args, line),
        "empiler" => algo::empiler(args, line),
        "depiler" => algo::depiler(args, line),
        "enfiler" => algo::enfiler(args, line),
        "defiler" => algo::defiler(args, line),
        "inserer_trie" | "inserer_trie_droite" => algo::inserer_trie(args, line),
        "prendre" => algo::prendre(args, line),
        "prendre_tant_que" => algo::prendre_tant_que(interp, args, line),
        "sauter" => algo::sauter(args, line),
        "transposer_liste" => algo::transposer_liste(args, line),
        "fenetre_glissante" => algo::fenetre_glissante(args, line),
        "recherche_binaire" => algo::recherche_binaire(args, line),
        "tranche" => algo::tranche(args, line),
        "cycle_iterateur" => algo::cycle(args, line),
        "repeter_liste" => algo::repeter_liste(args, line),
        "optimiser_liste" => algo::unique(args, line), // alias

        // ── TRIS ──────────────────────────────────────────────────────
        "tri_bulles" => algo::tri_bulles(args, line),
        "tri_fusion" => algo::tri_fusion(args, line),
        "tri_rapide" => algo::tri_rapide(args, line),
        "tri_par_comptage" => algo::tri_par_comptage(args, line),
        "bisect_gauche" => algo::bisect_gauche(args, line),

        // ── GRAPHES ───────────────────────────────────────────────────
        "graphe_creer" => algo::graphe_creer(args, line),
        "graphe_ajouter_noeud" => algo::graphe_ajouter_noeud(args, line),
        "graphe_ajouter_arete" => algo::graphe_ajouter_arete(args, line),
        "graphe_noeuds" => algo::graphe_noeuds(args, line),
        "graphe_voisins" => algo::graphe_voisins(args, line),
        "graphe_bfs" => algo::graphe_bfs(args, line),
        "graphe_dfs" => algo::graphe_dfs(args, line),
        "graphe_dijkstra" => algo::graphe_dijkstra(args, line),
        "graphe_bellman_ford" => algo::graphe_bellman_ford(args, line),
        "graphe_degre" => algo::graphe_degre(args, line),
        "graphe_composantes" => algo::graphe_composantes(args, line),
        "graphe_est_biparti" => algo::graphe_est_biparti(args, line),
        "graphe_colorer" => algo::graphe_colorer(args, line),
        "graphe_nb_couleurs" => algo::graphe_nb_couleurs(args, line),

        // ── MATRICES ──────────────────────────────────────────────────
        "matrice" | "matrice_creer" | "matrice_depuis_listes" => algo::matrice_creer(args, line),
        "matrice_afficher" => algo::matrice_afficher(args, line),
        "matrice_ajouter" => algo::matrice_ajouter(args, line),
        "matrice_multiplier" | "matrice_mult" => algo::matrice_multiplier(args, line),
        "matrice_transposer" | "matrice_transposee" => algo::matrice_transposer(args, line),
        "matrice_identite" => algo::matrice_identite(args, line),
        "matrice_ligne" => algo::matrice_ligne(args, line),
        "matrice_colonne" => algo::matrice_colonne(args, line),
        "determinant" => algo::determinant(args, line),
        "inverse_matrice" => algo::inverse_matrice(args, line),
        "decomp_svd" => algo::decomp_svd_stub(args, line),

        // ── ALÉATOIRE ─────────────────────────────────────────────────
        "aleatoire" | "alea" | "rand" | "alea_decimal" => Ok(Value::Float(crate::hasard::reel())),
        "aleatoire_entier" | "rand_int" => algo::rand_int(args, line),
        "melanger" | "shuffle" => algo::melanger(args, line),
        "choisir" | "choice" | "aleatoire_choix_pondere" if name.contains("pondere") => algo::choisir_pondere(args, line),
        "choisir" | "choice" => algo::choisir(args, line),
        "aleatoire_echantillon" => algo::echantillon(args, line),
        "aleatoire_permutation" => algo::melanger(args, line),
        "aleatoire_uniforme" => algo::rand_uniforme(args, line),
        "aleatoire_gaussien" => algo::rand_gaussien(args, line),
        "aleatoire_exponentiel" => algo::rand_exponentiel(args, line),
        "aleatoire_graine" => match args.first() {
            Some(Value::Int(n)) if args.len() == 1 => { crate::hasard::semer(*n as u64); Ok(Value::Null) }
            _ => Err(FariError::at("aleatoire_graine(n) : un entier est attendu.", line)),
        },

        // ── HASH / CRYPTO ─────────────────────────────────────────────
        "sha256" | "hacher_sha256" => system::sha256(args, line),
        "md5" | "hacher_md5" => system::md5(args, line),
        "hmac_signer" => system::hmac_signer(args, line),
        "base64_encoder" | "encoder_base64" => system::base64_encode(args, line),
        "base64_decoder" | "decoder_base64" => system::base64_decode(args, line),
        "base64_vers_octets" => system::base64_vers_octets(args, line),
        "generer_mot_de_passe" => system::generer_mdp(args, line),
        "generer_token" => system::generer_token(args, line),
        "hacher_mdp" | "clef_depuis_mdp" | "cle_depuis_mdp" => system::hacher_mdp(args, line),
        "verifier_mdp" => system::verifier_mdp(args, line),
        "chiffrer_xor" => system::chiffrer_xor(args, line),
        "dechiffrer_xor" => system::dechiffrer_xor(args, line),
        "generer_clef_aes" | "generer_cle_aes" => system::generer_clef_aes(args, line),
        "chiffrer_aes" => chiffrement::chiffrer_aes(args, line),
        "dechiffrer_aes" => chiffrement::dechiffrer_aes(args, line),
        "dechiffrer_aes_ancien" => chiffrement::dechiffrer_aes_ancien(args, line),
        "rsa_generer_clefs" | "rsa_generer_cles" | "rsa_chiffrer" | "rsa_dechiffrer" | "rsa_signer" =>
            Err(FariError::at("RSA: utilisez 'hmac_signer' ou 'sha256' en Rust.", line)),

        // ── UUID ──────────────────────────────────────────────────────
        "uuid" | "uuid_generer" | "uuid_v4" => Ok(Value::Str(uuid::Uuid::new_v4().to_string())),
        "uuid_v1" => Ok(Value::Str(uuid::Uuid::now_v1(&[1,2,3,4,5,6]).to_string())),
        "uuid_generer_court" => Ok(Value::Str(uuid::Uuid::new_v4().to_string().replace('-', "")[..16].to_string())),
        "uuid_valider" => {
            let s = args.first().map(|v| v.to_display()).unwrap_or_default();
            Ok(Value::Bool(uuid::Uuid::parse_str(&s).is_ok()))
        }
        "uuid_vers_bytes" => {
            let s = args.first().map(|v| v.to_display()).unwrap_or_default();
            let u = uuid::Uuid::parse_str(&s).map_err(|e| FariError::at(e.to_string(), line))?;
            Ok(Value::Bytes(u.as_bytes().to_vec()))
        }
        "uuid_depuis_bytes" => {
            if let Some(Value::Bytes(b)) = args.first() {
                let u = uuid::Uuid::from_slice(b).map_err(|e| FariError::at(e.to_string(), line))?;
                return Ok(Value::Str(u.to_string()));
            }
            Err(FariError::at("uuid_depuis_bytes(): octets requis.", line))
        }

        // ── DATES ─────────────────────────────────────────────────────
        "maintenant" | "date_maintenant" => system::maintenant(args, line),
        "timestamp" => system::timestamp(args, line),
        "date_hui" => system::date_hui(args, line),
        "formater_date" | "date_formater" => system::formater_date(args, line),
        "ajouter_jours" => system::ajouter_jours(args, line),
        "difference_jours" => system::difference_jours(args, line),
        "jour" => system::jour(args, line),
        "mois" => system::mois(args, line),
        "annee" => system::annee(args, line),
        "heure" => system::heure_fn(args, line),
        "heure_utc" => system::heure_utc(args, line),
        "numero_semaine" => system::numero_semaine(args, line),
        "jour_semaine" => system::jour_semaine(args, line),

        // ── TERMINAL ──────────────────────────────────────────────────
        "couleur_terminal" | "terminal_couleur_fond" => system::couleur_terminal(args, line),
        "terminal_gras" => system::terminal_style("bold", line),
        "terminal_souligne" => system::terminal_style("underline", line),
        "terminal_inverse" => system::terminal_style("reverse", line),
        "terminal_effacer_ecran" | "vider_ecran" | "cls" => {
            print!("\x1B[2J\x1B[1;1H");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            Ok(Value::Null)
        }
        "effacer_ligne" => { print!("\x1B[2K\r"); Ok(Value::Null)}
        "terminal_largeur" => system::terminal_largeur(line),
        "terminal_hauteur" => system::terminal_hauteur(line),
        "curseur_position" => system::curseur_position(args, line),
        "terminal_titre" => {
            let t = args.first().map(|v| v.to_display()).unwrap_or_default();
            print!("\x1B]0;{}\x07", t);
            Ok(Value::Null)
        }
        "terminal_info_systeme" => system::terminal_info_systeme(line),
        "notification" => {
            let msg = args.first().map(|v| v.to_display()).unwrap_or_default();
            eprintln!("[NOTIF] {}", msg);
            Ok(Value::Null)
        }

        // ── SYSTÈME ───────────────────────────────────────────────────
        "executer_commande" | "python" | "python_eval" => system::executer_commande(args, line),
        "lancer_processus" => system::lancer_processus(args, line),
        "arguments" | "args_ligne" => {
            // Le script puis ses arguments, quel que soit le lancement
            // (`fari script`, `fari --shell script`, programme empaqueté).
            let a: Vec<Value> = interp.shell.arguments.iter().cloned().map(Value::Str).collect();
            Ok(Value::List(crate::value::FariList::nouvelle(a)))
        }
        "variable_systeme" | "env_var" | "env_obtenir_tout" if name == "env_obtenir_tout" => system::env_tout(line),
        "variable_systeme" | "env_var" => system::env_var(args, line),
        "env_definir" => system::env_definir(args, line),
        "env_supprimer" => system::env_supprimer(args, line),
        "env_contient" => system::env_contient(args, line),
        "env_charger_dotenv" => system::env_charger_dotenv(args, line),
        "systeme_os" => Ok(Value::Str(std::env::consts::OS.to_string())),
        "systeme_machine" => Ok(Value::Str(std::env::consts::ARCH.to_string())),
        "systeme_version" => Ok(Value::Str(concat!("Fari ", env!("CARGO_PKG_VERSION"), " (Rust)").to_string())),
        "systeme_processeur" => Ok(Value::Str(std::env::consts::ARCH.to_string())),
        "fari_version" => Ok(Value::Str(env!("CARGO_PKG_VERSION").to_string())),
        "nom_hote_local" => system::nom_hote_local(line),
        "ip_locale" => system::ip_locale(line),
        "ping_hote" => system::ping_hote(args, line),
        "dns_resoudre" => system::dns_resoudre(args, line),
        "memoire_disponible" | "memoire_utilisation" => system::memoire_info(name, line),
        "cpu_usage" => Ok(Value::Float(0.0)),
        "mesurer_temps" | "benchmark" => system::mesurer_temps(interp, args, line),
        // `attendre(fil)` attend la fin du fil (comme `attendre_fil`) ;
        // `attendre(ms)` fait une pause.
        "attendre" if matches!(args.first(), Some(Value::Fil(_))) => attendre_fil(args.into_iter().next().unwrap_or(Value::Null), line),
        "attendre" => {
            let ms = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            crate::interruption::dormir(ms.max(0) as u64).map_err(|e| FariError::at(e.message, line))?;
            Ok(Value::Null)
        }
        "sortir" | "quitter" => {
            // Ferme la session Fari-Navigator (si ouverte) par du code
            // normal avant `process::exit` — sinon sa fermeture n'arrive
            // qu'au tear-down des thread-locals, qui accède alors à une
            // autre TLS déjà détruite et fait paniquer/SIGABRT le processus.
            let _ = navigator::fermer(vec![], line);
            crate::tui::restaurer();
            let code = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            let _ = std::io::Write::flush(&mut std::io::stdout());
            std::process::exit(code.clamp(0, 255) as i32)
        }
        "erreur" | "lever_erreur" => {
            let msg = args.into_iter().next().map(|v| v.to_display()).unwrap_or_default();
            Err(FariError::at(msg, line))
        }
        "asserter" | "assertion" => system::asserter(args, line),
        "assaier_vrai" => system::assaier_vrai(args, line),
        "assaier_faux" => system::assaier_faux(args, line),
        "assaier_egal" => system::assaier_egal(args, line),
        "assaier_proche" => system::assaier_proche(args, line),
        "assaier_erreur" => Ok(Value::Null), // géré à l'interpréteur
        "rapport_tests" | "reinitialiser_tests" => system::rapport_tests(name, line),
        "heriter" => system::heriter(interp, args, line),
        "inspecter" | "inspecter_variables" => system::inspecter(interp, args, line),
        "inspecter_archet" => system::inspecter_archet(interp, args, line),
        "inspecter_savir" => system::inspecter_savir(interp, args, line),
        "lister_archets" | "archets_disponibles" => system::lister_archets(interp, line),
        "lister_savirs" => system::lister_savirs(interp, line),
        "variables_disponibles" | "afficher_variables" => system::variables_disponibles(interp, line),
        "aide" | "help" => {
            println!("╔══════════════════════════════════════════════════╗");
            println!("║{:<50}║", concat!("           Fari ", env!("CARGO_PKG_VERSION"), " — Aide rapide"));
            println!("╠══════════════════════════════════════════════════╣");
            println!("║ Déclaration  : quet x <- 42                      ║");
            println!("║ Affichage    : dist \"Bonjour {{nom}}\"             ║");
            println!("║ Condition    : si x > 0 ... altresi ... ci fine  ║");
            println!("║ Appartenance : si x in liste ...                 ║");
            println!("║ Augmenté     : x +<- 1  x *<- 2  x -<- n        ║");
            println!("║ Boucle while : in quant x < 10 ... ci fine       ║");
            println!("║ Pour chaque  : por cadhuna v in liste ... ci fine ║");
            println!("║ Plage        : de i <- 1 jusques a 10 ... ci fine ║");
            println!("║ Fonction     : savir nom(a, b=0) ... ci fine      ║");
            println!("║ Lambda       : savir(x): x * 2                   ║");
            println!("║ Classe       : archet Nom ... savir creer(soi)    ║");
            println!("║ Instance     : x <- nouveau Nom(args)            ║");
            println!("║ Retour       : returnar valeur                   ║");
            println!("║ Interrompre  : cessar  |  Continuer : avant      ║");
            println!("║ Essayer      : assaier ... si damno e ... ci fine ║");
            println!("║ Surcharge    : __ajouter__ __texte__ __egal__ ... ║");
            println!("║ Commande     : $ ls -la | grep fari              ║");
            println!("║ Capture      : quet t <- $(date +%H:%M)          ║");
            println!("║ Écran plein  : tui_ouvrir() tui_ecrire(x, y, t)  ║");
            println!("║ Shell/fenêtre: fari --shell  |  fari --terminal  ║");
            println!("║ Jeu          : jeu_ouvrir(t, l, h) jeu_image()   ║");
            println!("║ Maths        : symboles x  resoudre(x² < 4, x)   ║");
            println!("║ Exact        : ½ + ⅓   √12   2 ** 100   30!      ║");
            println!("║ Unités       : 30 km/h en m/s   2 kg * 9.81 m/s² ║");
            println!("║ Mesures      : 9.81 ± 0.02 m/s²  constante(\"G\")  ║");
            println!("╚══════════════════════════════════════════════════╝");
            Ok(Value::Null)
        }
        "pprint" | "pprint_afficher" | "pprint_compact" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            println!("{}", interp.display_value(&v));
            Ok(Value::Null)
        }
        "deboguer" | "afficher_trace" => {
            for a in &args { eprintln!("[DBG] {}", a.to_repr()); }
            Ok(args.into_iter().next().unwrap_or(Value::Null))
        }
        "memoriser" => Ok(args.into_iter().next().unwrap_or(Value::Null)),
        "global_definir" => system::global_definir(interp, args, line),
        "global_obtenir" => system::global_obtenir(interp, args, line),
        "global_supprimer" => system::global_supprimer(interp, args, line),
        "global_lister" => system::global_lister(interp, line),

        // ── OPÉRATIONS BITS ───────────────────────────────────────────
        "bit_et" => math::bit_et(args, line),
        "bit_ou" => math::bit_ou(args, line),
        "bit_xor" => math::bit_xor(args, line),
        "bit_non" => math::bit_non(args, line),
        "bit_gauche" => math::bit_gauche(args, line),
        "bit_droite" => math::bit_droite(args, line),
        "bit_mettre" => math::bit_mettre(args, line),
        "bit_effacer" => math::bit_effacer(args, line),
        "bit_teste" => math::bit_teste(args, line),
        "bit_inverser" => math::bit_inverser(args, line),

        // ── FONCTIONNEL ───────────────────────────────────────────────
        "grouper_par" => algo::grouper_par(interp, args, line),
        "frequences" | "compter_occurrences" => algo::frequences(args, line),
        "zip_dict" | "dict_de" | "listes_vers_dict" => algo::zip_dict(args, line),
        "decouper" | "decouper_en" => algo::decouper(args, line),
        "pivoter_dict" | "inverser_dict" => algo::pivoter_dict(args, line),
        "compter_si" => algo::compter_si(interp, args, line),
        "tout" | "tous" => algo::tout(interp, args, line),
        "aucun" => algo::aucun(interp, args, line),
        "certains" | "quelques" => algo::certains(interp, args, line),

        "lignes" => {
            let s = args.into_iter().next().unwrap_or(Value::Null).to_display();
            let ls: Vec<Value> = s.lines().map(|l| Value::Str(l.to_string())).collect();
            Ok(Value::List(crate::value::FariList::nouvelle(ls)))
        }
        "mots" => {
            let s = args.into_iter().next().unwrap_or(Value::Null).to_display();
            let ws: Vec<Value> = s.split_whitespace().map(|w| Value::Str(w.to_string())).collect();
            Ok(Value::List(crate::value::FariList::nouvelle(ws)))
        }
        "copie_profonde" | "clone_profond" => {
            Ok(args.into_iter().next().unwrap_or(Value::Null).deep_clone())
        }

        "composer" => algo::composer(interp, args, line),
        "currifier" => algo::currifier(interp, args, line),
        "memoiser_auto" | "appliquer_memo" | "cache_appeler" => algo::memoiser(interp, args, line),
        "si_alors" => algo::si_alors(interp, args, line),
        "repeter_appliquer" => algo::repeter_appliquer(interp, args, line),

        // ── IMPOSSIBLE (Python-only) ───────────────────────────────────
        n if n.starts_with("numpy_") || n.starts_with("tf_") || n.starts_with("ml_") ||
             n.starts_with("cv_") || n.starts_with("gpio_") ||
             n.starts_with("nltk_") || n.starts_with("sym_") || n.starts_with("aws_") ||
             n.starts_with("docker_") || n.starts_with("k8s_") || n.starts_with("graphique_") ||
             n.starts_with("rabbit_") || n.starts_with("mqtt_") || n.starts_with("ldap_") ||
             n.starts_with("mongo_") || n.starts_with("modbus_") || n.starts_with("wasm_") =>
        {
            Err(FariError::at(
                format!("'{}': non disponible — dépend d'une bibliothèque Python.", name), line
            ))
        }
        "parler" | "parler_voix" | "ecouter_microphone" | "transcrire_audio" | "sauvegarder_parole" =>
            Err(FariError::at("Audio/voix: non disponible en Rust.", line)),
        n if n == "lire_pdf" || n == "pdf_creer" || n == "pdf_sauvegarder" || n == "pages_pdf" || n.starts_with("pdf_") =>
            Err(FariError::at("PDF: bibliothèque non disponible.", line)),
        "creer_image" | "ouvrir_image" | "sauvegarder_image" | "convertir_image" | "redimensionner_image" |
        "rogner_image" | "rotation_image" | "niveaux_gris" | "pixel_image" | "pixels_image" |
        "taille_image" =>
            Err(FariError::at("Images: bibliothèque non disponible (pour les jeux : image_charger, image_creer, image_sauver).", line)),
        "qr_creer" | "creer_qr" | "code_barres_creer" | "creer_code_barre" =>
            Err(FariError::at("QR/codes-barres: bibliothèque non disponible.", line)),
        "ouvrir_navigateur" | "ouvrir_url" | "ouvrir_onglet" =>
            system::ouvrir_navigateur(args, line),
        "envoyer_courriel" | "envoyer_courriel_html" =>
            Err(FariError::at("Email: ajoutez la crate 'lettre' pour l'envoi SMTP.", line)),
        "boite_message" | "boite_question" | "boite_saisie" | "fenetre" | "bouton" |
        "etiquette" | "canvas" | "champ_texte" | "cellule" | "lancer_fenetre" | "ouvrir_fenetre" =>
            Err(FariError::at("GUI (tkinter): non disponible en Rust.", line)),

        // ── NAVIGATEUR (Fari-Navigator / pont Electron-Blink) ─────────
        "visita" | "visiter"           => navigator::visita(args, line),
        "atende" | "attendre_page"     => navigator::atende(args, line),
        "lit"    | "lire_page"         => navigator::lit(args, line),
        "clic"   | "cliquer"           => navigator::clic(args, line),
        "escriu" | "saisir_champ"      => navigator::escriu(args, line),
        "survoler" | "survol"          => navigator::survoler(args, line),
        "focaliser" | "focus_element"  => navigator::focaliser(args, line),
        "selectionner" | "choisir_option" => navigator::choisir(args, line),
        "cocher" | "case_cocher"       => navigator::cocher(args, line),
        "soumettre" | "envoyer_formulaire" => navigator::soumettre(args, line),
        "touche" | "presser_touche"    => navigator::touche(args, line),
        "taper" | "clavier"            => navigator::taper(args, line),
        "retour" | "page_precedente"   => navigator::retour(args, line),
        "avancer" | "page_suivante"    => navigator::avancer(args, line),
        "recharger" | "rafraichir"     => navigator::recharger(args, line),
        "element_existe" | "existe_element" => navigator::existe(args, line),
        "compter_elements" | "nombre_elements" => navigator::compter(args, line),
        "visible" | "est_visible"      => navigator::visible(args, line),
        "valeur" | "valeur_champ"      => navigator::valeur(args, line),
        "html" | "html_element"        => navigator::html(args, line),
        "attribut" | "lire_attribut"   => navigator::attribut(args, line),
        "attributs" | "lire_attributs" => navigator::attributs(args, line),
        "textes" | "tous_textes"       => navigator::textes(args, line),
        "atende_url" | "attendre_url"  => navigator::atende_url(args, line),
        "atende_texte" | "attendre_texte" => navigator::atende_texte(args, line),
        "atende_absent" | "attendre_absent" => navigator::atende_absent(args, line),
        "dialogue" | "repondre_dialogue" => navigator::dialogue(args, line),
        "captura" | "capturer" | "photo" => navigator::captura(args, line),
        "depausa" | "televersa" | "deposer_fichier" => navigator::depausa(args, line),
        "executa" | "evalua" | "executer_js" => navigator::executa(args, line),
        "requetes" | "requetes_reseau" => navigator::requetes(args, line),
        "reseau_ecouter" | "ecouter_reseau" => navigator::reseau_ecouter(args, line),
        "atende_requete" | "attendre_requete" => navigator::atende_requete(args, line),
        "reponse_ecouter" | "ecouter_reponses" => navigator::reponse_ecouter(args, line),
        "atende_reponse" | "attendre_reponse" => navigator::atende_reponse(args, line),
        "reponses" => navigator::reponses(args, line),
        "cookies" => navigator::cookies(args, line),
        "cookie" => navigator::cookie(args, line),
        "cookie_mettre" | "definir_cookie" => navigator::cookie_mettre(args, line),
        "stockage" | "local_lire" => navigator::stockage(args, line),
        "stockage_mettre" | "local_ecrire" => navigator::stockage_mettre(args, line),
        "desfila" | "faire_defiler" | "defiler_page" => navigator::defiler(args, line),
        "desfila_vers" | "defiler_vers" => navigator::defiler_vers(args, line),
        "pdf" | "imprimer_pdf" | "exporter_pdf" => navigator::pdf(args, line),
        "geolocaliser" | "geolocalisation" | "position_gps" => navigator::geolocaliser(args, line),
        "permetre" | "permettre" | "accorder_permission" => navigator::permetre(args, line),
        "glisser" | "glisser_deposer" | "faire_glisser" => navigator::glisser(args, line),
        "cadres" | "iframes" | "lister_cadres" => navigator::cadres(args, line),
        "cadre_executa" | "executa_cadre" | "cadre_evalua" => navigator::cadre_executa(args, line),
        "cadre_lit" | "lire_cadre" => navigator::cadre_lit(args, line),
        "atende_cadre" | "attendre_cadre" => navigator::atende_cadre(args, line),
        "cadre_visita" | "cadre_visiter" | "naviguer_cadre" => navigator::cadre_visita(args, line),
        "bloquer" | "bloquer_requete" => navigator::bloquer(args, line),
        "rediriger" | "rediriger_requete" => navigator::rediriger(args, line),
        "substituer" | "substituer_reponse" => navigator::substituer(args, line),
        "authentifier" | "auth_http" => navigator::authentifier(args, line),
        "emuler" | "emuler_appareil" => navigator::emuler(args, line),
        "emuler_reinit" | "reinit_emulation" => navigator::emuler_reinit(args, line),
        "har" | "exporter_har" => navigator::har(args, line),
        "enregistrer" | "enregistrer_session" | "screencast" => navigator::enregistrer(args, line),
        "video" | "assembler_video" | "video_mjpeg" => navigator::video(args, line),
        "montage" | "monter_video" => navigator::montage(args, line),
        "anime" | "apng" | "png_anime" => navigator::anime(args, line),
        "diff" | "diff_image" | "comparer_captures" => navigator::diff(args, line),
        "rapport" | "rapport_comparaison" => navigator::rapport(args, line),
        "curseur" | "curseur_placer" | "souris" => navigator::curseur(args, line),
        "curseur_cacher" | "cacher_curseur" => navigator::curseur_cacher(args, line),
        "curseur_trajet" | "animer_curseur" => navigator::curseur_trajet(args, line),
        "dom_structure" | "structure_dom" => navigator::dom_structure(args, line),
        "dom_diff" | "comparer_dom" => navigator::dom_diff(args, line),
        "dom_surligner" | "surligner_dom" => navigator::dom_surligner(args, line),
        "dom_instantane" | "instantane_dom" => navigator::dom_instantane(args, line),
        "dom_fantomes" | "fantomes_dom" => navigator::dom_fantomes(args, line),
        "dom_effacer_marques" | "effacer_marques" => navigator::dom_effacer_marques(args, line),
        "onglet_nouveau" | "nouvel_onglet" => navigator::onglet_nouveau(args, line),
        "onglet" | "aller_onglet"      => navigator::onglet(args, line),
        "onglets" | "nombre_onglets"   => navigator::onglets(args, line),
        "onglet_fermer" | "fermer_onglet" => navigator::onglet_fermer(args, line),
        "navigateur_fermer" | "fermer_navigateur" => navigator::fermer(args, line),

        // ── CONCURRENCE (vrais threads) ───────────────────────────────
        "partage" | "partager" | "cellule_partagee" =>
            Ok(Value::Cellule(std::sync::Arc::new(std::sync::Mutex::new(
                args.into_iter().next().unwrap_or(Value::Null))))),
        "fil" | "lancer_fil" | "thread" => interp.fil_spawn(args),
        "attendre_fil" | "joindre_fil" => attendre_fil(
            args.into_iter().next().unwrap_or(Value::Null), line),
        "attendre_fils" | "joindre_tout" | "joindre_fils" => attendre_tout(args, line),

        // ── SHELL ─────────────────────────────────────────────────────
        "sh" | "shell" => {
            let cmd = texte_commande(&args, name, line)?;
            crate::shell::executer(interp, &cmd, line).map(|s| Value::Int(s as i64))
        }
        "sh_sortie" | "shell_sortie" => {
            let cmd = texte_commande(&args, name, line)?;
            crate::shell::capturer(interp, &cmd, line).map(Value::Str)
        }
        "sh_lignes" | "shell_lignes" => {
            let cmd = texte_commande(&args, name, line)?;
            let sortie = crate::shell::capturer(interp, &cmd, line)?;
            let lignes = sortie.lines().map(|l| Value::Str(l.to_string())).collect();
            Ok(Value::List(crate::value::FariList::nouvelle(lignes)))
        }
        "sh_statut" | "shell_statut" => Ok(Value::Int(interp.shell.statut as i64)),

        // ── ÉCRAN PLEIN (TUI) ─────────────────────────────────────────
        n if n.starts_with("tui_") && crate::tui::NOMS.contains(&n) => crate::tui::appeler(n, args, line),

        // ── JEUX VIDÉO (fenêtre, dessin, entrées, son, manettes, 3D…) ──
        n if crate::jeu::est_fonction(n) => crate::jeu::appeler(interp, n, args, line),

        // ── INCONNU ───────────────────────────────────────────────────
        _ => {
            // `quet f <- 5` puis `f(1)` : la variable existe, mais sa valeur
            // ne s'appelle pas (les valeurs appelables sont traitées par
            // `call_function` ; une prédéfinie de même nom l'emporte).
            if let Some(v) = interp.env.get(name) {
                return Err(FariError::at(format!("'{}' n'est pas appelable.", v.type_name()), line));
            }
            let e = FariError::at(format!("Fonction '{}' inconnue.", name), line);
            let siennes: Vec<String> = interp.env.all_vars().into_iter()
                .filter(|(_, v)| matches!(v, Value::Func(_))).map(|(k, _)| k).collect();
            let candidats = noms().iter().copied().chain(siennes.iter().map(String::as_str));
            Err(match crate::error::suggest(name, candidats) {
                Some(h) => e.with_hint(h),
                None => e,
            })
        }
    }
}

/// Texte de commande, premier argument de `sh(…)` et compagnie.
fn texte_commande(args: &[Value], name: &str, line: usize) -> FariResult<String> {
    match args.first() {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        _ => Err(FariError::at(format!("{name}(commande) : un texte de commande est attendu."), line)),
    }
}

/// Noms des fonctions prédéfinies (complétion du shell, `type`), relevés une
/// fois pour toutes dans les motifs de `call`.
pub fn noms() -> &'static [&'static str] {
    static NOMS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NOMS.get_or_init(|| {
        let src: &'static str = include_str!("mod.rs");
        let debut = src.find("pub fn call(").unwrap_or(0);
        let corps = &src[debut..];
        let corps = &corps[..corps.find("\n}\n").unwrap_or(corps.len())];
        let mut noms = Vec::new();
        for ligne in corps.lines() {
            let l = ligne.trim_start();
            let l = l.strip_prefix('|').map(str::trim_start).unwrap_or(l);
            if !l.starts_with('"') { continue; }
            let motif = match l.find("=>") {
                Some(i) => &l[..i],
                None if l.trim_end().ends_with('|') => l,
                None => continue,
            };
            let motif = motif.split(" if ").next().unwrap_or(motif);
            let morceaux: Vec<&str> = motif.split('|').map(str::trim).filter(|m| !m.is_empty()).collect();
            let valides = morceaux.iter().all(|m| {
                m.len() > 2 && m.starts_with('"') && m.ends_with('"')
                    && m[1..m.len() - 1].chars().all(|c| c.is_alphanumeric() || c == '_')
            });
            if valides {
                noms.extend(morceaux.iter().map(|m| &m[1..m.len() - 1]));
            }
        }
        noms.extend_from_slice(crate::tui::NOMS);
        noms.extend_from_slice(crate::jeu::noms());
        noms.extend(crate::maths::noms());
        noms.extend(crate::musique::noms());
        noms.extend(crate::science::noms());
        noms.sort_unstable();
        noms.dedup();
        noms
    })
}

pub use methods::{list_method, dict_method, str_method, set_method, queue_method, stack_method};

/// `attendre(fil)` — joint le thread et renvoie son résultat (propagée si le thread a levé).
fn attendre_fil(fil: Value, line: usize) -> FariResult<Value> {
    match fil {
        Value::Fil(h) => {
            let fin = crate::attente::joindre_fil(&h).map_err(|e| FariError::at(e.message, line))?;
            match fin {
                Ok(res) => res, // FariResult<Value> renvoyé par le thread
                Err(_) => Err(FariError::at("attendre: le fil a paniqué.", line)),
            }
        }
        _ => Err(FariError::at("attendre: l'argument doit être un fil (résultat de fil(...)).", line)),
    }
}

/// `attendre_tout([fils])` — joint tous les fils et renvoie la liste de leurs résultats.
fn attendre_tout(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let fils = match args.into_iter().next() {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => return Err(FariError::at("attendre_tout([fils]): une liste de fils est attendue.", line)),
    };
    let mut res = Vec::with_capacity(fils.len());
    for fil in fils { res.push(attendre_fil(fil, line)?); }
    Ok(Value::List(crate::value::FariList::nouvelle(res)))
}
