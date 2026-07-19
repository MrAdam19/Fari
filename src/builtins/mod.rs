pub mod math;
pub mod text;
pub mod io;
pub mod algo;
pub mod system;
pub mod methods;
pub mod navigator;
pub mod net;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

pub fn call(interp: &mut Interpreter, name: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    // ── I/O ───────────────────────────────────────────────────────────
    match name {
        "entree" | "saisir" => return io::builtin_entree(args, line),
        "dist" | "dire" | "afficher" | "imprimer" | "ecrire_ecran" => {
            let mut parts = Vec::with_capacity(args.len());
            for a in &args { parts.push(interp.display_value(a)); }
            println!("{}", parts.join(" "));
            return Ok(Value::Null);
        }
        "dire_err" => {
            for a in &args { eprint!("{}", a.to_display()); }
            eprintln!();
            return Ok(Value::Null);
        }
        "ecrire" => return io::builtin_ecrire(args, line),
        "lire" | "lire_fichier" => return io::builtin_lire_fichier(args, line),
        "ajouter_fichier" | "ajouter_a" => return io::builtin_ajouter_fichier(args, line),
        "existe" | "existe_fichier" | "chemin_existe" | "chemin_est_fichier" => return io::builtin_existe(args, line),
        "chemin_est_dossier" => return io::builtin_est_dossier(args, line),
        "supprimer_fichier" => return io::builtin_supprimer_fichier(args, line),
        "supprimer_dossier" => return io::builtin_supprimer_dossier(args, line),
        "lister_dossier" | "chemin_lister" => return io::builtin_lister_dossier(args, line),
        "chemin_lister_recursif" => return io::builtin_lister_recursif(args, line),
        "creer_dossier" | "chemin_creer_dossier" | "creer_chemin" => return io::builtin_creer_dossier(args, line),
        "copier_fichier" => return io::builtin_copier_fichier(args, line),
        "deplacer" | "chemin_renommer" => return io::builtin_deplacer(args, line),
        "taille_fichier" | "chemin_taille" => return io::builtin_taille_fichier(args, line),
        "taille_dossier" => return io::builtin_taille_dossier(args, line),
        "espace_disque" => return io::builtin_espace_disque(args, line),
        "chemin_joindre" => return io::builtin_chemin_joindre(args, line),
        "chemin_parent" => return io::builtin_chemin_parent(args, line),
        "chemin_nom" => return io::builtin_chemin_nom(args, line),
        "chemin_extension" => return io::builtin_chemin_extension(args, line),
        "chemin_sans_extension" => return io::builtin_chemin_sans_extension(args, line),
        "chemin_absolu" => return io::builtin_chemin_absolu(args, line),
        "chemin_courant" => return io::builtin_chemin_courant(args, line),
        "lire_octets" => return io::builtin_lire_octets(args, line),
        "ecrire_octets" => return io::builtin_ecrire_octets(args, line),
        "lire_csv" => return io::builtin_lire_csv(args, line),
        "ecrire_csv" => return io::builtin_ecrire_csv(args, line),
        "lire_json" | "depuis_json" => return io::builtin_lire_json(args, line),
        "ecrire_json" | "vers_json" => return io::builtin_ecrire_json(args, line),
        "json_analyser" | "json_parser" => return io::builtin_json_analyser(args, line),
        "json_texte" | "json_dumps" | "json_chaine" => return io::builtin_json_texte(args, line),
        "valider_json" => return io::builtin_valider_json(args, line),
        "lire_yaml" | "yaml_depuis_chaine" => return io::builtin_lire_yaml(args, line),
        "ecrire_yaml" | "yaml_vers_chaine" | "yaml_vers_texte" => return io::builtin_ecrire_yaml(args, line),
        "lire_xml" | "xml_analyser" | "xml_analyser_fichier" => return io::builtin_lire_xml(args, line),
        "creer_xml" | "xml_construire" | "xml_depuis_chaine" => return io::builtin_creer_xml(args, line),
        "xml_vers_chaine" | "xml_vers_texte" => return io::builtin_xml_vers_chaine(args, line),
        "compresser_gzip" => return io::builtin_compresser_gzip(args, line),
        "decompresser_gzip" => return io::builtin_decompresser_gzip(args, line),
        "creer_zip" => return io::builtin_creer_zip(args, line),
        "extraire_zip" => return io::builtin_extraire_zip(args, line),
        "lister_zip" => return io::builtin_lister_zip(args, line),
        "http_get" | "telecharger" => return io::builtin_http_get(args, line),
        "http_post" | "envoyer" => return io::builtin_http_post(args, line),
        "telecharger_json" => return io::builtin_telecharger_json(args, line),
        "ouvrir_bd" => return io::builtin_ouvrir_bd(interp, args, line),
        "fermer_bd" => return io::builtin_fermer_bd(interp, args, line),
        "executer_sql" => return io::builtin_executer_sql(interp, args, line),
        "requete_sql" => return io::builtin_requete_sql(interp, args, line),
        "requete_une_sql" => return io::builtin_requete_une_sql(interp, args, line),
        "config_creer" => return io::builtin_config_creer(args, line),
        "config_charger" | "lire_config" => return io::builtin_config_charger(args, line),
        "config_sauvegarder" | "ecrire_config" => return io::builtin_config_sauvegarder(args, line),
        "config_definir" => return io::builtin_config_definir(args, line),
        "config_obtenir" => return io::builtin_config_obtenir(args, line),
        "config_cles" => return io::builtin_config_cles(args, line),

        // ── RÉSEAU (sockets bruts, au-delà du client HTTP) ──────────────────
        "connecter_tcp" => return net::connecter_tcp(interp, args, line),
        "envoyer_tcp" => return net::envoyer_tcp(interp, args, line),
        "recevoir_tcp" => return net::recevoir_tcp(interp, args, line),
        "fermer_tcp" => return net::fermer_tcp(interp, args, line),
        "ecouter_tcp" => return net::ecouter_tcp(interp, args, line),
        "accepter_tcp" => return net::accepter_tcp(interp, args, line),
        "fermer_ecoute_tcp" => return net::fermer_ecoute_tcp(interp, args, line),
        "socket_udp" => return net::socket_udp(interp, args, line),
        "envoyer_udp" => return net::envoyer_udp(interp, args, line),
        "recevoir_udp" => return net::recevoir_udp(interp, args, line),
        "fermer_udp" => return net::fermer_udp(interp, args, line),

        // ── ACTIVITYPUB (serveur fédéré, un acteur par appel) ───────────────
        "ap_acteur_creer" => return crate::activitypub::ap_acteur_creer(args, line),
        "ap_acteur_info" => return crate::activitypub::ap_acteur_info(args, line),
        "ap_publier_note" => return crate::activitypub::ap_publier_note(args, line),
        "ap_suivre" => return crate::activitypub::ap_suivre(args, line),
        "ap_abonnes" => return crate::activitypub::ap_abonnes(args, line),
        "ap_suivis" => return crate::activitypub::ap_suivis(args, line),
        "ap_boite_reception" => return crate::activitypub::ap_boite_reception(args, line),
        "ap_boite_envoi" => return crate::activitypub::ap_boite_envoi(args, line),
        "ap_resoudre" => return crate::activitypub::ap_resoudre(args, line),
        "ap_serveur_ecouter" => return crate::activitypub::ap_serveur_ecouter(args, line),

        // ── GUI (tier 1 : boîtes de dialogue bloquantes ; tier 2 : fenêtre
        // réactive avec callbacks Fari — egui/eframe) ──────────────────────
        "gui_message" => return crate::gui::gui_message(args, line),
        "gui_confirmer" => return crate::gui::gui_confirmer(args, line),
        "gui_saisir" => return crate::gui::gui_saisir(args, line),
        "gui_formulaire" => return crate::gui::gui_formulaire(args, line),
        "gui_fenetre" => return crate::gui::gui_fenetre(interp, args, line),

        // ── Agents IA (Claude Messages API, HTTP brut via ureq) ─────────────
        "ia_demander" => return crate::ia::ia_demander(args, line),
        "ia_agent" => return crate::ia::ia_agent(interp, args, line),
        "ia_creer_agent" => return crate::ia::ia_creer_agent(interp, args, line),
        "ia_envoyer" => return crate::ia::ia_envoyer(interp, args, line),
        "ia_historique" => return crate::ia::ia_historique(interp, args, line),
        "ia_fermer_agent" => return crate::ia::ia_fermer_agent(interp, args, line),

        // ── MATH ──────────────────────────────────────────────────────
        "absolu" | "abs" => return math::absolu(args, line),
        "arrondir" | "round" => return math::arrondir(args, line),
        "plancher" | "floor" => return math::plancher(args, line),
        "plafond" | "ceil" => return math::plafond(args, line),
        "racine" | "sqrt" => return math::racine(args, line),
        "puissance" | "pow" => return math::puissance(args, line),
        "logarithme" | "log" | "log10" => return math::logarithme(args, line),
        "ln" => return math::ln(args, line),
        "log2" => return math::log2(args, line),
        "sinus" | "sin" => return math::sinus(args, line),
        "cosinus" | "cos" => return math::cosinus(args, line),
        "tangente" | "tan" => return math::tangente(args, line),
        "pi" => return Ok(Value::Float(std::f64::consts::PI)),
        "e" => return Ok(Value::Float(std::f64::consts::E)),
        "inf" => return Ok(Value::Float(f64::INFINITY)),
        "pgcd" => return math::pgcd(args, line),
        "ppcm" => return math::ppcm(args, line),
        "signe" => return math::signe(args, line),
        "clamp" => return math::clamp(args, line),
        "modulo" => return math::modulo_fn(args, line),
        "est_pair" => return math::est_pair(args, line),
        "est_impair" => return math::est_impair(args, line),
        "est_positif" => return math::est_positif(args, line),
        "est_negatif" => return math::est_negatif(args, line),
        "est_premier" => return math::est_premier(args, line),
        "est_mersenne" => return math::est_mersenne(args, line),
        "est_annee_bissextile" => return math::est_annee_bissextile(args, line),
        "crible_eratosthene" => return math::crible_eratosthene(args, line),
        "premiers_jusqua" | "premiers_jusque" => return math::premiers_jusqua(args, line),
        "mersenne_premiers" => return math::mersenne_premiers(args, line),
        "nombres_entre" => return math::nombres_entre(args, line),
        "fibonacci_liste" => return math::fibonacci_liste(args, line),
        "fibonacci_mod" => return math::fibonacci_mod(args, line),
        "fibonacci_matriciel" => return math::fibonacci_matriciel(args, line),
        "factorielle_math" | "factorielle" => return math::factorielle(args, line),
        "binomial" => return math::binomial(args, line),
        "euler_phi" => return math::euler_phi(args, line),
        "jacobi_symbol" => return math::jacobi_symbol(args, line),
        "mobius" => return math::mobius(args, line),
        "karatsuba" => return math::karatsuba(args, line),
        "bisection" | "bisection_racine" => return math::bisection(args, line),
        "newton_raphson" => return math::newton_raphson(interp, args, line),
        "integrale_numerique" => return math::integrale_numerique(interp, args, line),
        "complexe_creer" | "nombre_complexe" => return math::complexe_creer(args, line),
        "complexe_module" => return math::complexe_module(args, line),
        "complexe_argument" => return math::complexe_argument(args, line),
        "complexe_conjugue" => return math::complexe_conjugue(args, line),
        "complexe_reel" => return math::complexe_reel(args, line),
        "complexe_imaginaire" | "complexe_imag" => return math::complexe_imaginaire(args, line),
        "complexe_depuis_polaire" => return math::complexe_depuis_polaire(args, line),
        "complexe_polaire" => return math::complexe_polaire(args, line),
        "fraction_creer" | "fraction" => return math::fraction_creer(args, line),
        "fraction_num" | "fraction_numerateur" => return math::fraction_num(args, line),
        "fraction_den" | "fraction_denominateur" => return math::fraction_den(args, line),
        "fraction_ajouter" => return math::fraction_ajouter(args, line),
        "fraction_soustraire" => return math::fraction_soustraire(args, line),
        "fraction_multiplier_frac" => return math::fraction_multiplier(args, line),
        "fraction_diviser" => return math::fraction_diviser(args, line),
        "fraction_vers_decimal" | "fraction_nombre" => return math::fraction_decimal(args, line),
        "fraction_chaine" | "fraction_texte" => return math::fraction_chaine(args, line),
        "decimal" | "precision_decimale" => return math::decimal_set_prec(args, line),
        "poly_creer" => return math::poly_creer(args, line),
        "poly_evaluer" => return math::poly_evaluer(args, line),
        "poly_deriver" => return math::poly_deriver(args, line),
        "poly_ajouter" => return math::poly_ajouter(args, line),
        "poly_multiplier" => return math::poly_multiplier(args, line),
        "poly_racines" => return math::poly_racines(args, line),
        "poly_vers_texte" => return math::poly_vers_texte(args, line),

        // ── STATISTIQUES ──────────────────────────────────────────────
        "moyenne" => return math::moyenne(args, line),
        "mediane" => return math::mediane(args, line),
        "variance" => return math::variance(args, line),
        "ecart_type" => return math::ecart_type(args, line),
        "correlation" | "stat_correlation" => return math::correlation(args, line),
        "covariance" | "stat_covariance" => return math::covariance(args, line),
        "quartiles" | "stat_quantiles" => return math::quartiles(args, line),
        "mode_stat" | "stat_mode" => return math::mode_stat(args, line),
        "stat_modes" => return math::stat_modes(args, line),
        "somme" => return math::somme(args, line),
        "minimum" | "min" => return math::minimum(args, line),
        "maximum" | "max" => return math::maximum(args, line),
        "regression_lineaire_stat" | "stat_regression" => return math::regression_lineaire(args, line),
        "stat_fmean" => return math::stat_fmean(args, line),
        "stat_geometric_mean" => return math::stat_geometric_mean(args, line),
        "stat_harmonic_mean" => return math::stat_harmonic_mean(args, line),
        "test_hypothese" => return math::test_hypothese(args, line),
        "softmax" => return math::softmax(args, line),
        "normaliser" | "normaliser_vecteur" => return math::normaliser(args, line),
        "similitude_cosinus" => return math::similitude_cosinus(args, line),
        "produit_scalaire" | "hadamard" => return math::produit_scalaire(args, line),
        "norme_matrice" => return math::norme_matrice(args, line),

        // ── CONVERSIONS ───────────────────────────────────────────────
        "texte" | "str" | "en_chaine" | "chaine" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            // Respecte __texte__ pour les instances (cohérent avec dist)
            return Ok(Value::Str(interp.display_value(&v)));
        }
        "entier" | "int" | "en_nombre" if name != "en_nombre" || true => return math::conv_entier(args, line),
        "reel" | "float" => return math::conv_reel(args, line),
        "bool_val" | "booleen" => {
            return Ok(Value::Bool(args.into_iter().next().unwrap_or(Value::Null).is_truthy()));
        }
        "octets" | "vers_octets" => return text::vers_octets(args, line),
        "octets_vers_texte" => return text::octets_vers_texte(args, line),
        "liste" => return math::conv_liste(args, line),
        "dict" | "dictionnaire" => return Ok(Value::Dict(crate::value::FariDict(
            std::sync::Arc::new(std::sync::Mutex::new(indexmap::IndexMap::new()))
        ))),
        "en_binaire" | "bits_vers_binaire" => return text::en_binaire(args, line),
        "en_hexadecimal" => return text::en_hexadecimal(args, line),
        "en_octal" => return text::en_octal(args, line),
        "depuis_binaire" | "depuis" if name == "depuis_binaire" => return text::depuis_binaire(args, line),
        "depuis_hexadecimal" => return text::depuis_hexadecimal(args, line),
        "depuis_octal" => return text::depuis_octal(args, line),
        "depuis_binaire" => return text::depuis_binaire(args, line),
        "formater_nombre" => return text::formater_nombre(args, line),
        "formater_duree" | "duree" => return text::formater_duree(args, line),
        "compter_bits" => return text::compter_bits(args, line),

        // ── TYPES ─────────────────────────────────────────────────────
        "longueur" | "len" => {
            if let Some(Value::Instance(inst)) = args.first() {
                let class_name = inst.class_name.clone();
                if interp.find_method(&class_name, "__longueur__").is_some() {
                    let v = args.into_iter().next().unwrap();
                    return interp.call_instance_method(v, "__longueur__", vec![], line);
                }
            }
            return math::longueur(args, line);
        }
        "type" | "type_de" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            let t = match &v {
                Value::Instance(inst) => inst.class_name.clone(),
                _ => v.type_name().to_string(),
            };
            return Ok(Value::Str(t));
        }
        "infer_type" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            return Ok(Value::Str(v.type_name().to_string()));
        }
        "est_neant" | "est_noient" | "est_null" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Null) | None))),
        "est_entier" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Int(_))))),
        "est_reel" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Float(_))))),
        "est_chaine" | "est_texte" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Str(_))))),
        "est_liste" => return Ok(Value::Bool(matches!(args.first(), Some(Value::List(_))))),
        "est_dict" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Dict(_))))),
        "est_bool" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Bool(_))))),
        "est_archet" | "est_instance" => return system::est_instance(interp, args, line),
        "est_savir" => return Ok(Value::Bool(matches!(args.first(), Some(Value::Func(_))))),
        "type_asserter" | "type_verifier" => return math::type_asserter(args, line),

        // ── CHAÎNES ───────────────────────────────────────────────────
        "majuscules" | "majuscule" => return text::majuscules(args, line),
        "minuscules" | "minuscule" => return text::minuscules(args, line),
        "capitaliser" => return text::capitaliser(args, line),
        "joindre" => return text::joindre(args, line),
        "diviser" | "split" | "diviser_motif" => return text::diviser(args, line),
        "remplacer" | "remplacer_motif" => return text::remplacer(args, line),
        "formater" | "format" => return text::formater(args, line),
        "ord" | "code_caractere" => return text::ord(args, line),
        "chr" | "caractere" => return text::chr(args, line),
        "contient" | "contient_texte" | "assaier_contient" if name.starts_with("assaier") => return text::contient(args, line),
        "contient" | "contient_texte" => return text::contient(args, line),
        "commence_par" => return text::commence_par(args, line),
        "finit_par" => return text::finit_par(args, line),
        "sous_chaine" => return text::sous_chaine(args, line),
        "chercher" | "index_de" => return text::chercher(args, line),
        "compter" => return text::compter(args, line),
        "compter_mots" => return text::compter_mots(args, line),
        "compter_caracteres" => return text::compter_caracteres(args, line),
        "aligner_droite" => return text::aligner_droite(args, line),
        "aligner_gauche" => return text::aligner_gauche(args, line),
        "centrer_texte" | "centrer" => return text::centrer_texte(args, line),
        "tronquer" | "texte_tronquer" => return text::tronquer(args, line),
        "epurer" => return text::epurer(args, line),
        "sans_accents" | "normaliser_texte" => return text::sans_accents(args, line),
        "rot13" | "chiffre_cesar" => return text::rot13_ou_cesar(args, line),
        "palindrome" => return text::palindrome(args, line),
        "anagramme" => return text::anagramme(args, line),
        "distance_levenshtein" => return text::distance_levenshtein(args, line),
        "similarite_texte" | "diff_ratio" | "chercher_similaire" => return text::similarite_texte(args, line),
        "encoder_html" => return text::encoder_html(args, line),
        "decoder_html" => return text::decoder_html(args, line),
        "encoder_url" => return text::encoder_url(args, line),
        "decoder_url" => return text::decoder_url(args, line),
        "markdown_vers_html_simple" => return text::markdown_html(args, line),
        "texte_envelopper" | "envelopper_texte" | "texte_envelopper_lignes" => return text::envelopper_texte(args, line),
        "texte_indenter" | "texte_dedenter" => return text::indenter(args, line),
        "unicode_normaliser" => return text::unicode_normaliser(args, line),
        "unicode_nom" => return text::unicode_nom(args, line),
        "unicode_categorie" => return text::unicode_categorie(args, line),
        "email_analyser" => return text::email_analyser(args, line),
        "email_extraire_adresses" => return text::email_extraire_adresses(args, line),
        "valider_carte_bancaire" => return text::valider_carte_bancaire(args, line),

        // ── REGEX ─────────────────────────────────────────────────────
        "regex_chercher" | "regex_match" | "chercher_groupes" | "matcher" | "correspond" => return text::regex_chercher(args, line),
        "regex_trouver_tout" | "regex_findall" | "chercher_tout" => return text::regex_findall(args, line),
        "regex_remplacer" | "regex_sub" => return text::regex_remplacer(args, line),
        "regex_teste" | "correspond_motif" => return text::regex_teste(args, line),
        "chercher_groupes_nommes" => return text::regex_groupes_nommes(args, line),

        // ── COLLECTIONS ───────────────────────────────────────────────
        "intervalle" | "portee" => return algo::intervalle(args, line),
        "trier" | "sort" => {
            // If second arg is a key function, use trier_par
            if args.get(1).map(|v| matches!(v, Value::Func(_))).unwrap_or(false) {
                return algo::trier_par(interp, args, line);
            }
            return algo::trier(args, line);
        }
        "trier_par" => return algo::trier_par(interp, args, line),
        "trier_nombres" => return algo::trier_nombres(args, line),
        "inverser" | "reverse" => return algo::inverser(args, line),
        "aplatir" | "flatten" | "plat" => return algo::aplatir(args, line),
        "unique" | "dedoublonner" => return algo::unique(args, line),
        "enumerer" => return algo::enumerer(args, line),
        "zip_listes" | "zip" | "compresser" => return algo::zip_listes(args, line),
        "filtrer" => return algo::filtrer(interp, args, line),
        "cartographier" | "mapper" | "appliquer" | "aplat_transformer" => return algo::cartographier(interp, args, line),
        "reduire" => return algo::reduire(interp, args, line),
        "partition" => return algo::partition(interp, args, line),
        "ensemble" | "set" => return algo::ensemble(args, line),
        "ensemble_ajouter" => return algo::ensemble_ajouter(args, line),
        "ensemble_retirer" => return algo::ensemble_retirer(args, line),
        "ensemble_contient" => return algo::ensemble_contient(args, line),
        "ensemble_liste" => return algo::ensemble_liste(args, line),
        "file_nouvelle" | "file" => return Ok(Value::Queue(crate::value::FariQueue(
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()))))),
        "file_taille" => return algo::file_taille(args, line),
        "file_vide" => return algo::file_vide(args, line),
        "pile_nouvelle" | "pile" => return Ok(Value::Stack(crate::value::FariStack(
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()))))),
        "pile_taille" => return algo::pile_taille(args, line),
        "pile_vide" => return algo::pile_vide(args, line),
        "empiler" => return algo::empiler(args, line),
        "depiler" => return algo::depiler(args, line),
        "enfiler" => return algo::enfiler(args, line),
        "defiler" => return algo::defiler(args, line),
        "inserer_trie" | "inserer_trie_droite" => return algo::inserer_trie(args, line),
        "prendre" => return algo::prendre(args, line),
        "prendre_tant_que" => return algo::prendre_tant_que(interp, args, line),
        "sauter" => return algo::sauter(args, line),
        "transposer_liste" => return algo::transposer_liste(args, line),
        "fenetre_glissante" => return algo::fenetre_glissante(args, line),
        "recherche_binaire" => return algo::recherche_binaire(args, line),
        "tranche" => return algo::tranche(args, line),
        "cycle_iterateur" => return algo::cycle(args, line),
        "repeter_liste" => return algo::repeter_liste(args, line),
        "optimiser_liste" => return algo::unique(args, line), // alias

        // ── TRIS ──────────────────────────────────────────────────────
        "tri_bulles" => return algo::tri_bulles(args, line),
        "tri_fusion" => return algo::tri_fusion(args, line),
        "tri_rapide" => return algo::tri_rapide(args, line),
        "tri_par_comptage" => return algo::tri_par_comptage(args, line),
        "bisect_gauche" => return algo::bisect_gauche(args, line),

        // ── GRAPHES ───────────────────────────────────────────────────
        "graphe_creer" => return algo::graphe_creer(args, line),
        "graphe_ajouter_noeud" => return algo::graphe_ajouter_noeud(args, line),
        "graphe_ajouter_arete" => return algo::graphe_ajouter_arete(args, line),
        "graphe_noeuds" => return algo::graphe_noeuds(args, line),
        "graphe_voisins" => return algo::graphe_voisins(args, line),
        "graphe_bfs" => return algo::graphe_bfs(args, line),
        "graphe_dfs" => return algo::graphe_dfs(args, line),
        "graphe_dijkstra" => return algo::graphe_dijkstra(args, line),
        "graphe_bellman_ford" => return algo::graphe_bellman_ford(args, line),
        "graphe_degre" => return algo::graphe_degre(args, line),
        "graphe_composantes" => return algo::graphe_composantes(args, line),
        "graphe_est_biparti" => return algo::graphe_est_biparti(args, line),
        "graphe_colorer" => return algo::graphe_colorer(args, line),
        "graphe_nb_couleurs" => return algo::graphe_nb_couleurs(args, line),

        // ── MATRICES ──────────────────────────────────────────────────
        "matrice" | "matrice_creer" | "matrice_depuis_listes" => return algo::matrice_creer(args, line),
        "matrice_afficher" => return algo::matrice_afficher(args, line),
        "matrice_ajouter" => return algo::matrice_ajouter(args, line),
        "matrice_multiplier" | "matrice_mult" => return algo::matrice_multiplier(args, line),
        "matrice_transposer" | "matrice_transposee" => return algo::matrice_transposer(args, line),
        "matrice_identite" => return algo::matrice_identite(args, line),
        "matrice_ligne" => return algo::matrice_ligne(args, line),
        "matrice_colonne" => return algo::matrice_colonne(args, line),
        "determinant" => return algo::determinant(args, line),
        "inverse_matrice" => return algo::inverse_matrice(args, line),
        "decomp_svd" => return algo::decomp_svd_stub(args, line),

        // ── ALÉATOIRE ─────────────────────────────────────────────────
        "aleatoire" | "alea" | "rand" => return Ok(Value::Float(rand::random::<f64>())),
        "aleatoire_entier" | "rand_int" | "alea_decimal" if name.contains("entier") || name.contains("decimal") =>
            return algo::rand_int(args, line),
        "alea_decimal" => return Ok(Value::Float(rand::random::<f64>())),
        "aleatoire_entier" | "rand_int" => return algo::rand_int(args, line),
        "melanger" | "shuffle" => return algo::melanger(args, line),
        "choisir" | "choice" | "aleatoire_choix_pondere" if name.contains("pondere") => return algo::choisir_pondere(args, line),
        "choisir" | "choice" => return algo::choisir(args, line),
        "aleatoire_echantillon" => return algo::echantillon(args, line),
        "aleatoire_permutation" => return algo::melanger(args, line),
        "aleatoire_uniforme" => return algo::rand_uniforme(args, line),
        "aleatoire_gaussien" => return algo::rand_gaussien(args, line),
        "aleatoire_exponentiel" => return algo::rand_exponentiel(args, line),
        "aleatoire_graine" => { rand::random::<f64>(); return Ok(Value::Null); }

        // ── HASH / CRYPTO ─────────────────────────────────────────────
        "sha256" | "hacher_sha256" => return system::sha256(args, line),
        "md5" | "hacher_md5" => return system::md5(args, line),
        "hmac_signer" => return system::hmac_signer(args, line),
        "base64_encoder" | "encoder_base64" => return system::base64_encode(args, line),
        "base64_decoder" | "decoder_base64" => return system::base64_decode(args, line),
        "generer_mot_de_passe" => return system::generer_mdp(args, line),
        "generer_token" => return system::generer_token(args, line),
        "hacher_mdp" | "cle_depuis_mdp" => return system::hacher_mdp(args, line),
        "verifier_mdp" => return system::verifier_mdp(args, line),
        "chiffrer_xor" => return system::chiffrer_xor(args, line),
        "dechiffrer_xor" => return system::dechiffrer_xor(args, line),
        "generer_cle_aes" => return system::generer_cle_aes(args, line),
        "chiffrer_aes" => return system::chiffrer_aes(args, line),
        "dechiffrer_aes" => return system::dechiffrer_aes(args, line),
        "rsa_generer_cles" | "rsa_chiffrer" | "rsa_dechiffrer" | "rsa_signer" =>
            return Err(FariError::at("RSA: utilisez 'hmac_signer' ou 'sha256' en Rust.", line)),

        // ── UUID ──────────────────────────────────────────────────────
        "uuid" | "uuid_generer" | "uuid_v4" => return Ok(Value::Str(uuid::Uuid::new_v4().to_string())),
        "uuid_v1" => return Ok(Value::Str(uuid::Uuid::now_v1(&[1,2,3,4,5,6]).to_string())),
        "uuid_generer_court" => return Ok(Value::Str(uuid::Uuid::new_v4().to_string().replace('-', "")[..16].to_string())),
        "uuid_valider" => {
            let s = args.first().map(|v| v.to_display()).unwrap_or_default();
            return Ok(Value::Bool(uuid::Uuid::parse_str(&s).is_ok()));
        }
        "uuid_vers_bytes" => {
            let s = args.first().map(|v| v.to_display()).unwrap_or_default();
            let u = uuid::Uuid::parse_str(&s).map_err(|e| FariError::at(e.to_string(), line))?;
            return Ok(Value::Bytes(u.as_bytes().to_vec()));
        }
        "uuid_depuis_bytes" => {
            if let Some(Value::Bytes(b)) = args.first() {
                let u = uuid::Uuid::from_slice(b).map_err(|e| FariError::at(e.to_string(), line))?;
                return Ok(Value::Str(u.to_string()));
            }
            return Err(FariError::at("uuid_depuis_bytes(): octets requis.", line));
        }

        // ── DATES ─────────────────────────────────────────────────────
        "maintenant" | "date_maintenant" => return system::maintenant(args, line),
        "timestamp" => return system::timestamp(args, line),
        "date_hui" => return system::date_hui(args, line),
        "formater_date" | "date_formater" => return system::formater_date(args, line),
        "ajouter_jours" => return system::ajouter_jours(args, line),
        "difference_jours" => return system::difference_jours(args, line),
        "jour" => return system::jour(args, line),
        "mois" => return system::mois(args, line),
        "annee" => return system::annee(args, line),
        "heure" => return system::heure_fn(args, line),
        "heure_utc" => return system::heure_utc(args, line),
        "numero_semaine" => return system::numero_semaine(args, line),
        "jour_semaine" => return system::jour_semaine(args, line),

        // ── TERMINAL ──────────────────────────────────────────────────
        "couleur_terminal" | "terminal_couleur_fond" => return system::couleur_terminal(args, line),
        "terminal_gras" => return system::terminal_style("bold", line),
        "terminal_souligne" => return system::terminal_style("underline", line),
        "terminal_inverse" => return system::terminal_style("reverse", line),
        "terminal_effacer_ecran" | "vider_ecran" | "cls" => {
            print!("\x1B[2J\x1B[1;1H");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            return Ok(Value::Null);
        }
        "effacer_ligne" => { print!("\x1B[2K\r"); return Ok(Value::Null); }
        "terminal_largeur" => return system::terminal_largeur(line),
        "terminal_hauteur" => return system::terminal_hauteur(line),
        "curseur_position" => return system::curseur_position(args, line),
        "terminal_titre" => {
            let t = args.first().map(|v| v.to_display()).unwrap_or_default();
            print!("\x1B]0;{}\x07", t);
            return Ok(Value::Null);
        }
        "terminal_info_systeme" => return system::terminal_info_systeme(line),
        "notification" => {
            let msg = args.first().map(|v| v.to_display()).unwrap_or_default();
            eprintln!("[NOTIF] {}", msg);
            return Ok(Value::Null);
        }

        // ── SYSTÈME ───────────────────────────────────────────────────
        "executer_commande" | "python" | "python_eval" => return system::executer_commande(args, line),
        "lancer_processus" => return system::lancer_processus(args, line),
        "arguments" | "args_ligne" => {
            let a: Vec<Value> = std::env::args().skip(1).map(Value::Str).collect();
            return Ok(Value::List(crate::value::FariList(std::sync::Arc::new(std::sync::Mutex::new(a)))));
        }
        "variable_systeme" | "env_var" | "env_obtenir_tout" if name == "env_obtenir_tout" => return system::env_tout(line),
        "variable_systeme" | "env_var" => return system::env_var(args, line),
        "env_definir" => return system::env_definir(args, line),
        "env_supprimer" => return system::env_supprimer(args, line),
        "env_contient" => return system::env_contient(args, line),
        "env_charger_dotenv" => return system::env_charger_dotenv(args, line),
        "systeme_os" => return Ok(Value::Str(std::env::consts::OS.to_string())),
        "systeme_machine" => return Ok(Value::Str(std::env::consts::ARCH.to_string())),
        "systeme_version" => return Ok(Value::Str("Fari 2.0 (Rust)".to_string())),
        "systeme_processeur" => return Ok(Value::Str(std::env::consts::ARCH.to_string())),
        "fari_version" => return Ok(Value::Str("2.0.0".to_string())),
        "nom_hote_local" => return system::nom_hote_local(line),
        "ip_locale" => return system::ip_locale(line),
        "ping_hote" => return system::ping_hote(args, line),
        "dns_resoudre" => return system::dns_resoudre(args, line),
        "memoire_disponible" | "memoire_utilisation" => return system::memoire_info(name, line),
        "cpu_usage" => return Ok(Value::Float(0.0)),
        "mesurer_temps" | "benchmark" => return system::mesurer_temps(interp, args, line),
        "attendre" => {
            let ms = args.first().and_then(|v| v.to_int()).unwrap_or(0);
            std::thread::sleep(std::time::Duration::from_millis(ms as u64));
            return Ok(Value::Null);
        }
        "sortir" | "quitter" => {
            // Ferme la session Fari-Navigator (si ouverte) par du code
            // normal avant `process::exit` — sinon sa fermeture n'arrive
            // qu'au tear-down des thread-locals, qui accède alors à une
            // autre TLS déjà détruite et fait paniquer/SIGABRT le processus.
            let _ = navigator::fermer(vec![], line);
            std::process::exit(0)
        }
        "erreur" | "lever_erreur" => {
            let msg = args.into_iter().next().map(|v| v.to_display()).unwrap_or_default();
            return Err(FariError::at(msg, line));
        }
        "asserter" | "assertion" => return system::asserter(args, line),
        "assaier_vrai" => return system::assaier_vrai(args, line),
        "assaier_faux" => return system::assaier_faux(args, line),
        "assaier_egal" => return system::assaier_egal(args, line),
        "assaier_proche" => return system::assaier_proche(args, line),
        "assaier_erreur" => return Ok(Value::Null), // géré à l'interpréteur
        "rapport_tests" | "reinitialiser_tests" => return system::rapport_tests(name, line),
        "heriter" => return system::heriter(interp, args, line),
        "inspecter" | "inspecter_variables" => return system::inspecter(interp, args, line),
        "inspecter_archet" => return system::inspecter_archet(interp, args, line),
        "inspecter_savir" => return system::inspecter_savir(interp, args, line),
        "lister_archets" | "archets_disponibles" => return system::lister_archets(interp, line),
        "lister_savirs" => return system::lister_savirs(interp, line),
        "variables_disponibles" | "afficher_variables" => return system::variables_disponibles(interp, line),
        "aide" | "help" => {
            println!("╔══════════════════════════════════════════════════╗");
            println!("║           Fari 2.0 — Aide rapide                 ║");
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
            println!("╚══════════════════════════════════════════════════╝");
            return Ok(Value::Null);
        }
        "pprint" | "pprint_afficher" | "pprint_compact" => {
            let v = args.into_iter().next().unwrap_or(Value::Null);
            println!("{}", interp.display_value(&v));
            return Ok(Value::Null);
        }
        "deboguer" | "afficher_trace" => {
            for a in &args { eprintln!("[DBG] {}", a.to_repr()); }
            return Ok(args.into_iter().next().unwrap_or(Value::Null));
        }
        "memoriser" => return Ok(args.into_iter().next().unwrap_or(Value::Null)),
        "global_definir" => return system::global_definir(interp, args, line),
        "global_obtenir" => return system::global_obtenir(interp, args, line),
        "global_supprimer" => return system::global_supprimer(interp, args, line),
        "global_lister" => return system::global_lister(interp, line),

        // ── OPÉRATIONS BITS ───────────────────────────────────────────
        "bit_et" => return math::bit_et(args, line),
        "bit_ou" => return math::bit_ou(args, line),
        "bit_xor" => return math::bit_xor(args, line),
        "bit_non" => return math::bit_non(args, line),
        "bit_gauche" => return math::bit_gauche(args, line),
        "bit_droite" => return math::bit_droite(args, line),
        "bit_mettre" => return math::bit_mettre(args, line),
        "bit_effacer" => return math::bit_effacer(args, line),
        "bit_teste" => return math::bit_teste(args, line),
        "bit_inverser" => return math::bit_inverser(args, line),

        // ── FONCTIONNEL ───────────────────────────────────────────────
        "grouper_par" => return algo::grouper_par(interp, args, line),
        "frequences" | "compter_occurrences" => return algo::frequences(args, line),
        "zip_dict" | "dict_de" | "listes_vers_dict" => return algo::zip_dict(args, line),
        "decouper" | "decouper_en" => return algo::decouper(args, line),
        "pivoter_dict" | "inverser_dict" => return algo::pivoter_dict(args, line),
        "compter_si" => return algo::compter_si(interp, args, line),
        "tout" | "tous" => return algo::tout(interp, args, line),
        "aucun" => return algo::aucun(interp, args, line),
        "certains" | "quelques" => return algo::certains(interp, args, line),

        "lignes" => {
            let s = args.into_iter().next().unwrap_or(Value::Null).to_display();
            let ls: Vec<Value> = s.lines().map(|l| Value::Str(l.to_string())).collect();
            return Ok(Value::List(crate::value::FariList(std::sync::Arc::new(std::sync::Mutex::new(ls)))));
        }
        "mots" => {
            let s = args.into_iter().next().unwrap_or(Value::Null).to_display();
            let ws: Vec<Value> = s.split_whitespace().map(|w| Value::Str(w.to_string())).collect();
            return Ok(Value::List(crate::value::FariList(std::sync::Arc::new(std::sync::Mutex::new(ws)))));
        }
        "copie_profonde" | "clone_profond" => {
            return Ok(args.into_iter().next().unwrap_or(Value::Null).deep_clone());
        }

        "composer" => return algo::composer(interp, args, line),
        "currifier" => return algo::currifier(interp, args, line),
        "memoiser_auto" | "appliquer_memo" | "cache_appeler" => return algo::memoiser(interp, args, line),
        "si_alors" => return algo::si_alors(interp, args, line),
        "repeter_appliquer" => return algo::repeter_appliquer(interp, args, line),

        // ── IMPOSSIBLE (Python-only) ───────────────────────────────────
        n if n.starts_with("numpy_") || n.starts_with("tf_") || n.starts_with("ml_") ||
             n.starts_with("cv_") || n.starts_with("jeu_") || n.starts_with("gpio_") ||
             n.starts_with("nltk_") || n.starts_with("sym_") || n.starts_with("aws_") ||
             n.starts_with("docker_") || n.starts_with("k8s_") || n.starts_with("graphique_") ||
             n.starts_with("rabbit_") || n.starts_with("mqtt_") || n.starts_with("ldap_") ||
             n.starts_with("mongo_") || n.starts_with("modbus_") || n.starts_with("wasm_") =>
        {
            return Err(FariError::at(
                format!("'{}': non disponible — dépend d'une bibliothèque Python.", name), line
            ));
        }
        "parler" | "parler_voix" | "ecouter_microphone" | "transcrire_audio" | "sauvegarder_parole" =>
            return Err(FariError::at("Audio/voix: non disponible en Rust.", line)),
        n if n == "lire_pdf" || n == "pdf_creer" || n == "pdf_sauvegarder" || n == "pages_pdf" || n.starts_with("pdf_") =>
            return Err(FariError::at("PDF: bibliothèque non disponible.", line)),
        "creer_image" | "ouvrir_image" | "sauvegarder_image" | "convertir_image" | "redimensionner_image" |
        "rogner_image" | "rotation_image" | "niveaux_gris" | "pixel_image" | "pixels_image" |
        "taille_image" | "dessiner_ligne" | "dessiner_rectangle" | "dessiner_cercle" | "dessiner_texte" =>
            return Err(FariError::at("Images: bibliothèque non disponible.", line)),
        "qr_creer" | "creer_qr" | "code_barres_creer" | "creer_code_barre" =>
            return Err(FariError::at("QR/codes-barres: bibliothèque non disponible.", line)),
        "ouvrir_navigateur" | "ouvrir_url" | "ouvrir_onglet" =>
            return system::ouvrir_navigateur(args, line),
        "envoyer_courriel" | "envoyer_courriel_html" =>
            return Err(FariError::at("Email: ajoutez la crate 'lettre' pour l'envoi SMTP.", line)),
        "boite_message" | "boite_question" | "boite_saisie" | "fenetre" | "bouton" |
        "etiquette" | "canvas" | "champ_texte" | "cellule" | "lancer_fenetre" | "ouvrir_fenetre" =>
            return Err(FariError::at("GUI (tkinter): non disponible en Rust.", line)),

        // ── NAVIGATEUR (Fari-Navigator / pont Electron-Blink) ─────────
        "visita" | "visiter"           => return navigator::visita(args, line),
        "atende" | "attendre_page"     => return navigator::atende(args, line),
        "lit"    | "lire_page"         => return navigator::lit(args, line),
        "clic"   | "cliquer"           => return navigator::clic(args, line),
        "escriu" | "saisir_champ"      => return navigator::escriu(args, line),
        "survoler" | "survol"          => return navigator::survoler(args, line),
        "focaliser" | "focus_element"  => return navigator::focaliser(args, line),
        "selectionner" | "choisir_option" => return navigator::choisir(args, line),
        "cocher" | "case_cocher"       => return navigator::cocher(args, line),
        "soumettre" | "envoyer_formulaire" => return navigator::soumettre(args, line),
        "touche" | "presser_touche"    => return navigator::touche(args, line),
        "taper" | "clavier"            => return navigator::taper(args, line),
        "retour" | "page_precedente"   => return navigator::retour(args, line),
        "avancer" | "page_suivante"    => return navigator::avancer(args, line),
        "recharger" | "rafraichir"     => return navigator::recharger(args, line),
        "element_existe" | "existe_element" => return navigator::existe(args, line),
        "compter_elements" | "nombre_elements" => return navigator::compter(args, line),
        "visible" | "est_visible"      => return navigator::visible(args, line),
        "valeur" | "valeur_champ"      => return navigator::valeur(args, line),
        "html" | "html_element"        => return navigator::html(args, line),
        "attribut" | "lire_attribut"   => return navigator::attribut(args, line),
        "attributs" | "lire_attributs" => return navigator::attributs(args, line),
        "textes" | "tous_textes"       => return navigator::textes(args, line),
        "atende_url" | "attendre_url"  => return navigator::atende_url(args, line),
        "atende_texte" | "attendre_texte" => return navigator::atende_texte(args, line),
        "atende_absent" | "attendre_absent" => return navigator::atende_absent(args, line),
        "dialogue" | "repondre_dialogue" => return navigator::dialogue(args, line),
        "captura" | "capturer" | "photo" => return navigator::captura(args, line),
        "depausa" | "televersa" | "deposer_fichier" => return navigator::depausa(args, line),
        "executa" | "evalua" | "executer_js" => return navigator::executa(args, line),
        "requetes" | "requetes_reseau" => return navigator::requetes(args, line),
        "reseau_ecouter" | "ecouter_reseau" => return navigator::reseau_ecouter(args, line),
        "atende_requete" | "attendre_requete" => return navigator::atende_requete(args, line),
        "reponse_ecouter" | "ecouter_reponses" => return navigator::reponse_ecouter(args, line),
        "atende_reponse" | "attendre_reponse" => return navigator::atende_reponse(args, line),
        "reponses" => return navigator::reponses(args, line),
        "cookies" => return navigator::cookies(args, line),
        "cookie" => return navigator::cookie(args, line),
        "cookie_mettre" | "definir_cookie" => return navigator::cookie_mettre(args, line),
        "stockage" | "local_lire" => return navigator::stockage(args, line),
        "stockage_mettre" | "local_ecrire" => return navigator::stockage_mettre(args, line),
        "desfila" | "faire_defiler" | "defiler_page" => return navigator::defiler(args, line),
        "desfila_vers" | "defiler_vers" => return navigator::defiler_vers(args, line),
        "pdf" | "imprimer_pdf" | "exporter_pdf" => return navigator::pdf(args, line),
        "geolocaliser" | "geolocalisation" | "position_gps" => return navigator::geolocaliser(args, line),
        "permetre" | "permettre" | "accorder_permission" => return navigator::permetre(args, line),
        "glisser" | "glisser_deposer" | "faire_glisser" => return navigator::glisser(args, line),
        "cadres" | "iframes" | "lister_cadres" => return navigator::cadres(args, line),
        "cadre_executa" | "executa_cadre" | "cadre_evalua" => return navigator::cadre_executa(args, line),
        "cadre_lit" | "lire_cadre" => return navigator::cadre_lit(args, line),
        "atende_cadre" | "attendre_cadre" => return navigator::atende_cadre(args, line),
        "cadre_visita" | "cadre_visiter" | "naviguer_cadre" => return navigator::cadre_visita(args, line),
        "bloquer" | "bloquer_requete" => return navigator::bloquer(args, line),
        "rediriger" | "rediriger_requete" => return navigator::rediriger(args, line),
        "substituer" | "substituer_reponse" => return navigator::substituer(args, line),
        "authentifier" | "auth_http" => return navigator::authentifier(args, line),
        "emuler" | "emuler_appareil" => return navigator::emuler(args, line),
        "emuler_reinit" | "reinit_emulation" => return navigator::emuler_reinit(args, line),
        "har" | "exporter_har" => return navigator::har(args, line),
        "enregistrer" | "enregistrer_session" | "screencast" => return navigator::enregistrer(args, line),
        "video" | "assembler_video" | "video_mjpeg" => return navigator::video(args, line),
        "montage" | "monter_video" => return navigator::montage(args, line),
        "anime" | "apng" | "png_anime" => return navigator::anime(args, line),
        "diff" | "diff_image" | "comparer_captures" => return navigator::diff(args, line),
        "rapport" | "rapport_comparaison" => return navigator::rapport(args, line),
        "curseur" | "curseur_placer" | "souris" => return navigator::curseur(args, line),
        "curseur_cacher" | "cacher_curseur" => return navigator::curseur_cacher(args, line),
        "curseur_trajet" | "animer_curseur" => return navigator::curseur_trajet(args, line),
        "dom_structure" | "structure_dom" => return navigator::dom_structure(args, line),
        "dom_diff" | "comparer_dom" => return navigator::dom_diff(args, line),
        "dom_surligner" | "surligner_dom" => return navigator::dom_surligner(args, line),
        "dom_instantane" | "instantane_dom" => return navigator::dom_instantane(args, line),
        "dom_fantomes" | "fantomes_dom" => return navigator::dom_fantomes(args, line),
        "dom_effacer_marques" | "effacer_marques" => return navigator::dom_effacer_marques(args, line),
        "onglet_nouveau" | "nouvel_onglet" => return navigator::onglet_nouveau(args, line),
        "onglet" | "aller_onglet"      => return navigator::onglet(args, line),
        "onglets" | "nombre_onglets"   => return navigator::onglets(args, line),
        "onglet_fermer" | "fermer_onglet" => return navigator::onglet_fermer(args, line),
        "navigateur_fermer" | "fermer_navigateur" => return navigator::fermer(args, line),

        // ── CONCURRENCE (vrais threads) ───────────────────────────────
        "partage" | "partager" | "cellule_partagee" =>
            return Ok(Value::Cellule(std::sync::Arc::new(std::sync::Mutex::new(
                args.into_iter().next().unwrap_or(Value::Null))))),
        "fil" | "lancer_fil" | "thread" => return interp.fil_spawn(args),
        "attendre_fil" | "joindre_fil" => return attendre_fil(
            args.into_iter().next().unwrap_or(Value::Null), line),
        "attendre_fils" | "joindre_tout" | "joindre_fils" => return attendre_tout(args, line),

        // ── INCONNU ───────────────────────────────────────────────────
        _ => return Err(FariError::at(format!("Fonction '{}' inconnue.", name), line)),
    }
}

pub use methods::{list_method, dict_method, str_method, set_method, queue_method, stack_method};

/// `attendre(fil)` — joint le thread et renvoie son résultat (propagée si le thread a levé).
fn attendre_fil(fil: Value, line: usize) -> FariResult<Value> {
    match fil {
        Value::Fil(h) => {
            let jh = h.lock().unwrap().take()
                .ok_or_else(|| FariError::at("attendre: ce fil a déjà été attendu.", line))?;
            match jh.join() {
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
        Some(Value::List(l)) => l.0.lock().unwrap().clone(),
        _ => return Err(FariError::at("attendre_tout([fils]): une liste de fils est attendue.", line)),
    };
    let mut res = Vec::with_capacity(fils.len());
    for fil in fils { res.push(attendre_fil(fil, line)?); }
    Ok(Value::List(crate::value::FariList(std::sync::Arc::new(std::sync::Mutex::new(res)))))
}
