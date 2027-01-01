# Médecine en Fari

> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**
> Ces fonctions appliquent des formules publiées et rendent des nombres.
> Elles ne posent pas de diagnostic, ne calculent aucune dose, ne donnent
> aucun conseil de traitement et ne disent jamais si un résultat est
> « normal ». Une question de santé se pose à un professionnel de santé.
>
> **Aucun spécialiste n'a relu ces pages ni leurs fonctions** : ni médecin, ni
> généticien, ni physicien, ni statisticien. Elles servent à apprendre.

Quatre-vingt-quatorze fonctions, en cinq pages. Chacune donne la formule, un
exemple, les limites et la source.

| Page | Fonctions |
|------|-----------|
| [Biostatistique](BIOSTATISTIQUE.md) : ce que vaut un test, un jugement ou une méthode de mesure ; comparer des groupes ; lien entre deux mesures ; durées de survie ; nombre de sujets ; synthèse d'études ; modèles ; risques concurrents ; figures | [`performance_test`](BIOSTATISTIQUE.md#performance-dun-test), [`valeurs_predictives`](BIOSTATISTIQUE.md#valeurs-prédictives), [`courbe_roc`](BIOSTATISTIQUE.md#courbe-roc), [`accord_kappa`](BIOSTATISTIQUE.md#accord-de-deux-juges), [`accord_juges`](BIOSTATISTIQUE.md#accord-de-plusieurs-juges), [`concordance`](BIOSTATISTIQUE.md#concordance-de-deux-mesures), [`correlation_intraclasse`](BIOSTATISTIQUE.md#corrélation-intraclasse), [`alpha_cronbach`](BIOSTATISTIQUE.md#questionnaire), [`test_mcnemar`](BIOSTATISTIQUE.md#test-de-mcnemar), [`test_fisher`](BIOSTATISTIQUE.md#tableaux-deffectifs), [`test_khi2`](BIOSTATISTIQUE.md#tableaux-deffectifs), [`test_mann_whitney`](BIOSTATISTIQUE.md#test-de-mann-et-whitney), [`test_wilcoxon`](BIOSTATISTIQUE.md#test-de-wilcoxon), [`anova`](BIOSTATISTIQUE.md#analyse-de-variance), [`test_kruskal_wallis`](BIOSTATISTIQUE.md#test-de-kruskal-et-wallis), [`comparer_deux_a_deux`](BIOSTATISTIQUE.md#comparer-les-groupes-deux-à-deux), [`corriger_p`](BIOSTATISTIQUE.md#corriger-des-valeurs-p), [`test_correlation`](BIOSTATISTIQUE.md#corrélation), [`taille_effet`](BIOSTATISTIQUE.md#taille-dun-effet), [`kaplan_meier`](BIOSTATISTIQUE.md#courbe-de-survie), [`test_logrank`](BIOSTATISTIQUE.md#test-du-log-rank), [`rapport_risques_instantanes`](BIOSTATISTIQUE.md#rapport-des-risques-instantanés), [`sujets_proportion`](BIOSTATISTIQUE.md#pour-estimer-une-proportion), [`sujets_deux_proportions`](BIOSTATISTIQUE.md#pour-comparer-deux-proportions), [`sujets_deux_moyennes`](BIOSTATISTIQUE.md#pour-comparer-deux-moyennes), [`sujets_deux_survies`](BIOSTATISTIQUE.md#pour-comparer-deux-survies), [`meta_analyse`](BIOSTATISTIQUE.md#synthèse-détudes), [`biais_publication`](BIOSTATISTIQUE.md#biais-de-publication), [`regression_multiple`](BIOSTATISTIQUE.md#régression-à-plusieurs-facteurs), [`regression_logistique`](BIOSTATISTIQUE.md#régression-logistique), [`regression_poisson`](BIOSTATISTIQUE.md#régression-de-poisson), [`modele_cox`](BIOSTATISTIQUE.md#modèle-de-cox), [`verifier_cox`](BIOSTATISTIQUE.md#vérifier-un-modèle-de-cox), [`incidence_cumulee`](BIOSTATISTIQUE.md#incidence-cumulée), [`test_gray`](BIOSTATISTIQUE.md#test-de-gray), [`tracer_survie`](BIOSTATISTIQUE.md#tracer-une-survie), [`tracer_roc`](BIOSTATISTIQUE.md#tracer-une-courbe-roc), [`tracer_concordance`](BIOSTATISTIQUE.md#tracer-une-concordance), [`tracer_foret`](BIOSTATISTIQUE.md#tracer-une-synthèse-détudes), [`tracer_entonnoir`](BIOSTATISTIQUE.md#tracer-un-entonnoir) |
| [Épidémiologie](EPIDEMIOLOGIE.md) : les maladies dans une population | [`prevalence`](EPIDEMIOLOGIE.md#prévalence), [`prevalence_corrigee`](EPIDEMIOLOGIE.md#prévalence-corrigée), [`incidence`](EPIDEMIOLOGIE.md#incidence), [`comparer_risques`](EPIDEMIOLOGIE.md#comparer-des-risques), [`comparer_taux`](EPIDEMIOLOGIE.md#comparer-des-taux), [`mesures_impact`](EPIDEMIOLOGIE.md#mesures-dimpact), [`population_type`](EPIDEMIOLOGIE.md#populations-types), [`standardisation_directe`](EPIDEMIOLOGIE.md#standardisation-directe), [`standardisation_indirecte`](EPIDEMIOLOGIE.md#standardisation-indirecte), [`mantel_haenszel`](EPIDEMIOLOGIE.md#mantel-et-haenszel), [`table_mortalite`](EPIDEMIOLOGIE.md#table-de-mortalité), [`annees_vie_perdues`](EPIDEMIOLOGIE.md#années-de-vie-perdues) |
| [Physiologie](PHYSIOLOGIE.md) : le fonctionnement du corps | [`pression_moyenne`](PHYSIOLOGIE.md#pression-artérielle-moyenne), [`debit_cardiaque`](PHYSIOLOGIE.md#débit-cardiaque), [`potentiel_membrane`](PHYSIOLOGIE.md#potentiel-de-membrane), [`imc`](PHYSIOLOGIE.md#indice-de-masse-corporelle), [`air_alveolaire`](PHYSIOLOGIE.md#air-alvéolaire), [`saturation_oxygene`](PHYSIOLOGIE.md#saturation-en-oxygène), [`contenu_oxygene`](PHYSIOLOGIE.md#contenu-du-sang-en-oxygène), [`espace_mort`](PHYSIOLOGIE.md#espace-mort), [`shunt_pulmonaire`](PHYSIOLOGIE.md#shunt-pulmonaire), [`compliance`](PHYSIOLOGIE.md#compliance), [`ejection_coeur`](PHYSIOLOGIE.md#éjection-du-cœur), [`debit_fick`](PHYSIOLOGIE.md#débit-par-la-méthode-de-fick), [`resistance_vasculaire`](PHYSIOLOGIE.md#résistance-vasculaire), [`tension_paroi`](PHYSIOLOGIE.md#tension-de-paroi), [`ecoulement_vaisseau`](PHYSIOLOGIE.md#écoulement-dans-un-vaisseau), [`onde_pouls`](PHYSIOLOGIE.md#onde-de-pouls), [`clairance`](PHYSIOLOGIE.md#clairance), [`fraction_filtration`](PHYSIOLOGIE.md#fraction-de-filtration), [`reabsorption_renale`](PHYSIOLOGIE.md#réabsorption), [`echange_capillaire`](PHYSIOLOGIE.md#échanges-à-travers-un-capillaire), [`pression_osmotique`](PHYSIOLOGIE.md#pression-osmotique), [`ph_sang`](PHYSIOLOGIE.md#ph-du-sang), [`influx_nerveux`](PHYSIOLOGIE.md#influx-nerveux), [`constante_espace`](PHYSIOLOGIE.md#constante-despace), [`quotient_respiratoire`](PHYSIOLOGIE.md#quotient-respiratoire), [`depense_energie`](PHYSIOLOGIE.md#dépense-dénergie), [`force_muscle`](PHYSIOLOGIE.md#force-dun-muscle), [`force_vitesse_muscle`](PHYSIOLOGIE.md#force-et-vitesse-dun-muscle), [`tension_sarcomere`](PHYSIOLOGIE.md#longueur-des-sarcomères), [`oeil_reduit`](PHYSIOLOGIE.md#œil-réduit) |
| [Imagerie](IMAGERIE.md) : la physique des images médicales, sans dose de rayonnement | [`attenuation_rayons_x`](IMAGERIE.md#atténuation-des-rayons-x), [`unites_hounsfield`](IMAGERIE.md#unités-de-hounsfield), [`frequence_larmor`](IMAGERIE.md#fréquence-de-larmor), [`signal_irm`](IMAGERIE.md#signal-dirm), [`echo_ultrasons`](IMAGERIE.md#écho-des-ultrasons), [`reflexion_ultrasons`](IMAGERIE.md#réflexion-des-ultrasons), [`doppler_sang`](IMAGERIE.md#doppler-du-sang) |
| [Génétique des familles](GENETIQUE.md) : situer un gène et mesurer la ressemblance, pour apprendre ; ni risque d'une personne ou d'une famille, ni conseil génétique | [`score_lod`](GENETIQUE.md#score-lod), [`distance_genetique`](GENETIQUE.md#distance-génétique), [`desequilibre_liaison`](GENETIQUE.md#déséquilibre-de-liaison), [`heritabilite_jumeaux`](GENETIQUE.md#héritabilité--les-jumeaux), [`heritabilite_parents`](GENETIQUE.md#héritabilité--parents-et-enfants) |

Ce qui existe déjà ailleurs dans Fari n'est pas refait ici : tests de
Student et ajustements dans [`DONNEES.md`](DONNEES.md), khi-deux
de conformité et modèle SIR dans [`BIOLOGIE.md`](BIOLOGIE.md), lois de
probabilité dans [`MATHS.md`](MATHS.md).

Les programmes de [`exemples/medecine/`](exemples/medecine/) montrent tout
cela en action. **Toutes les données des exemples sont inventées**, sauf
celles reprises d'une publication, qui est alors citée.

Dans les exemples, `# →` indique ce qu'affiche la ligne, et `# → ✦` une
erreur.

## Règles communes

**Les unités sont obligatoires.** Une grandeur physique s'écrit avec son
unité ; Fari convertit, et refuse une valeur sans unité ou d'une autre
nature. Des bornes larges (voir le tableau à la fin de chaque page)
attrapent les erreurs d'unité évidentes ; elles ne disent rien de l'état de
santé d'une personne. Seules les séries de mesures de la page
[Biostatistique](BIOSTATISTIQUE.md) peuvent être sans unité (un score, par
exemple) : alors, toutes ou aucune.

```
dist imc(70 kg, 175 cm).chiffres(3)              # → 22.9 kg/m²
dist imc(70 kg, 175 m)                           # → ✦ 175 m hors des bornes (175 cm ?)
dist imc(70 kg, 1.75)                            # → ✦ la taille s'écrit avec son unité
dist imc(1.75 m, 70 kg)                          # → ✦ la masse attend une unité comme 70 kg
```

Pour une valeur calculée ou lue dans un fichier, multiplier par l'unité :
`x * 1 kg`.

**Les effectifs** (nombres de personnes ou de cas) sont des entiers, sans
unité, positifs ou nuls. **Les proportions** s'écrivent `0.9` ou `90 %` ;
`90` tout court est une erreur.

**Rien n'est corrigé en silence.** Fari n'ajoute jamais 0,5 aux cases à
zéro, comme le font certains logiciels :

- un groupe vide (dénominateur nul) est une **erreur** ;
- quand une partie seulement du résultat n'existe pas, elle vaut `nul`, et
  la liste `indefinis` dit pourquoi.

**Les intervalles de confiance** sont à 95 % ; un dernier argument change
le niveau : `{"niveau": 90 %}`. Un intervalle ne tient compte que du
hasard de l'échantillonnage, pas des erreurs de mesure ni d'un échantillon
mal choisi.

**Les valeurs p** très petites restent exactes : sous 0,0001, elles
s'affichent en puissances de dix (`7.8×10⁻²²`), pas « 0.0 ». Ce sont des
nombres ordinaires pour les calculs et les comparaisons. Sous 10⁻³⁰⁰
environ, elles valent 0 : les nombres de l'ordinateur ne vont pas plus bas.
