//! Local UI labels. Reports, filenames and original diagnostics are never translated.
use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    French,
}

// GPUI renders on its main thread. Each test window has its own UI thread.
thread_local! { static LOCALE: Cell<Language> = const { Cell::new(Language::English) }; }

pub fn select(language: Language) {
    LOCALE.set(language);
    gpui_kit::component::set_locale(if french() { "fr" } else { "en" });
}

pub fn french() -> bool {
    LOCALE.get() == Language::French
}

pub fn tr(label: &'static str) -> &'static str {
    if !french() {
        return label;
    }
    match label {
        "Settings…" => "Réglages…",
        "Settings" => "Réglages",
        "Quit page" => "Quitter page",
        "File" => "Fichier",
        "Open PDFs…" => "Ouvrir des PDF…",
        "Open PDFs" => "Ouvrir des PDF",
        "Revalidate" => "Revérifier",
        "Export…" => "Exporter…",
        "Close document" => "Fermer le document",
        "Findings" => "Constats",
        "Search" => "Rechercher",
        "Next finding" => "Constat suivant",
        "Previous finding" => "Constat précédent",
        "Auto-detect" => "Détection auto",
        "Couldn’t save recent files." => "Impossible d’enregistrer les fichiers récents.",
        "Couldn’t open the file picker." => "Impossible d’ouvrir le sélecteur de fichiers.",
        "Validate all chosen files before exporting." => {
            "Vérifiez tous les fichiers choisis avant l’export."
        }
        "Report saved." => "Rapport enregistré.",
        "Couldn’t open save dialog." => "Impossible d’ouvrir la fenêtre d’enregistrement.",
        "Validation profile" => "Profil de validation",
        "Drop PDFs here" => "Déposez vos PDF ici",
        "All processing happens locally." => "Les fichiers sont traités sur votre appareil.",
        "PDF/UA for accessibility · PDF/A for archiving" => {
            "PDF/UA pour l’accessibilité · PDF/A pour l’archivage"
        }
        "Clear session" => "Vider la session",
        "Validating batch" => "Vérification du lot en cours",
        "Back to results" => "Retour aux résultats",
        "Validate" => "Vérifier",
        "Batch" => "Lot",
        "Rules" => "Règles",
        "Ready" => "Prêt",
        "Pending" => "En attente",
        "Validating" => "En cours",
        "Passed" => "Conforme",
        "Failed" => "Non conforme",
        "Needs profile" => "Profil requis",
        "Unable to validate" => "Vérification impossible",
        "Out of date" => "Résultat obsolète",
        "Cancelled" => "Annulé",
        "Open folder…" => "Ouvrir un dossier…",
        "Import PDFs" => "Importer les PDF",
        "No PDFs found in this folder." => "Aucun PDF dans ce dossier.",
        "All statuses" => "Tous les états",
        "Select filtered" => "Sélectionner le filtre",
        "Deselect all" => "Tout désélectionner",
        "Revalidate selected" => "Revérifier la sélection",
        "Export all…" => "Tout exporter…",
        "Export selected…" => "Exporter la sélection…",
        "Profile" => "Profil",
        "Status" => "État",
        "Failed rules" => "Échecs",
        "Duration" => "Durée",
        "Previous rows" => "Lignes précédentes",
        "More rows" => "Lignes suivantes",
        "Search findings or ISO IDs" => "Rechercher un constat ou un identifiant ISO",
        "No known page" => "Page inconnue",
        "Finding copied." => "Constat copié.",
        "Report copied." => "Rapport copié.",
        "Close" => "Fermer",
        "Copy report" => "Copier le rapport",
        "Compare" => "Comparer",
        "Comparison requires two completed checks of the same profile." => {
            "La comparaison nécessite deux vérifications terminées avec le même profil."
        }
        "Add a separate check" => "Ajouter une vérification",
        "Size unavailable" => "Taille inconnue",
        "Metadata" => "Métadonnées",
        "Encrypted" => "Chiffré",
        "Unencrypted" => "Non chiffré",
        "PDF properties unavailable" => "Propriétés du PDF indisponibles",
        "Open in viewer" => "Ouvrir dans le lecteur",
        "Reveal in folder" => "Afficher dans le dossier",
        "Manual" => "Manuel",
        "Detected" => "Détecté",
        "All implemented checks passed." => "Toutes les vérifications disponibles ont réussi.",
        "Automated checks alone cannot establish full accessibility." => {
            "Les vérifications automatiques seules ne garantissent pas une accessibilité complète."
        }
        "Choose PDF/UA for accessibility or PDF/A for archiving, then validate again." => {
            "Choisissez PDF/UA pour l’accessibilité ou PDF/A pour l’archivage, puis relancez la vérification."
        }
        "The parser rejected this PDF. Reopen a readable copy." => {
            "Le lecteur a rejeté ce PDF. Ouvrez une copie lisible."
        }
        "Review safety limits in Settings before retrying." => {
            "Consultez les limites de sécurité dans les réglages avant de réessayer."
        }
        "Check that the file is available and readable, then reopen it." => {
            "Vérifiez que le fichier est accessible et lisible, puis rouvrez-le."
        }
        "Reopen the file to retry." => "Rouvrez le fichier pour réessayer.",
        "Cancel pending check" => "Annuler la vérification",
        "File missing or inaccessible. Reopen it from its new location." => {
            "Fichier absent ou inaccessible. Rouvrez-le depuis son nouvel emplacement."
        }
        "The file changed. Revalidate to see current results." => {
            "Ce fichier a changé. Relancez la vérification pour actualiser les résultats."
        }
        "Checking the document locally…" => "Vérification locale du document…",
        "Choose profile to retry" => "Choisir le profil à vérifier",
        "Search findings" => "Rechercher un constat",
        "Filter by page number" => "Filtrer par numéro de page",
        "Reset filters" => "Effacer les filtres",
        "Group by rule" => "Par règle",
        "Group by page" => "Par page",
        "Expand all" => "Tout déplier",
        "Collapse all" => "Tout replier",
        "Previous" => "Précédent",
        "Next" => "Suivant",
        "No matching findings." => "Aucun constat correspondant.",
        "Expand" => "Déplier",
        "Collapse" => "Replier",
        "No object location" => "Objet inconnu",
        "Earlier groups" => "Groupes précédents",
        "More groups" => "Groupes suivants",
        "Copy finding" => "Copier le constat",
        "No object location available." => "Aucun objet associé.",
        "The diagnostic may describe only the first occurrence." => {
            "Le diagnostic peut décrire uniquement la première occurrence."
        }
        "Previous pages" => "Pages précédentes",
        "More pages" => "Pages suivantes",
        "Previous objects" => "Objets précédents",
        "More objects" => "Objets suivants",
        "Page unavailable." => "Page indisponible.",
        "Hide preview" => "Masquer l’aperçu",
        "Preview" => "Aperçu",
        "Previous page" => "Page précédente",
        "Next page" => "Page suivante",
        "Thumbnails" => "Miniatures",
        "Fit page" => "Page entière",
        "Fit width" => "Pleine largeur",
        "Zoom out" => "Réduire",
        "Zoom in" => "Agrandir",
        "Rendering page…" => "Rendu de la page…",
        "Findings on this page" => "Constats de cette page",
        "Select folder" => "Choisir un dossier",
        "Couldn’t open the folder picker." => "Impossible d’ouvrir le sélecteur de dossiers.",
        "About page" => "À propos de page",
        "About" => "À propos",
        "Cancel" => "Annuler",
        "Save" => "Enregistrer",
        "Issue tracker" => "Signaler un problème",
        "Third-party notices" => "Licences des tiers",
        "Appearance" => "Apparence",
        "System" => "Système",
        "Light" => "Clair",
        "Dark" => "Sombre",
        "Interface size" => "Taille de l’interface",
        "Concurrent checks" => "Vérifications simultanées",
        "Report format" => "Format du rapport",
        "Plain text" => "Texte brut",
        "High contrast" => "Contraste élevé",
        "Default profile" => "Profil par défaut",
        "Revalidate after external changes" => "Revérifier après une modification externe",
        "Validate on open" => "Vérifier à l’ouverture",
        "Remember recent files" => "Mémoriser les fichiers récents",
        "Clear history" => "Effacer l’historique",
        "Export" => "Exportation",
        "Omit local paths from shared reports" => {
            "Masquer les chemins locaux dans les rapports partagés"
        }
        "Choose export folder…" => "Choisir le dossier d’export…",
        "PDF folder" => "Dossier du PDF",
        "Use PDF folder" => "Utiliser le dossier du PDF",
        "Advanced safety limits" => "Limites de sécurité avancées",
        "Reset limits" => "Réinitialiser les limites",
        "Implemented rules" => "Règles disponibles",
        "Document metadata" => "Métadonnées du document",
        "Logical structure" => "Structure logique",
        "Back" => "Retour",
        "This catalogue lists identifiers the engine can report. It does not show which tests ran on a particular document." => {
            "Ce catalogue répertorie les identifiants du moteur. Il ne détaille pas les vérifications effectuées sur un document donné."
        }
        "Normalized document information and XMP fields retained by page." => {
            "Informations du document et champs XMP normalisés conservés par page."
        }
        "No metadata fields available." => "Aucune métadonnée disponible.",
        "Reading structure…" => "Lecture de la structure…",
        "Structure truncated at the inspection limit." => {
            "Structure tronquée à la limite d’inspection."
        }
        "No logical structure root found." => "Aucune racine de structure logique trouvée.",
        "Repeated reference" => "Référence répétée",
        "Role unavailable" => "Rôle inconnu",
        "Language" => "Langue",
        "Input file (bytes)" => "Fichier source (octets)",
        "Decoded stream (bytes)" => "Flux décodé (octets)",
        "Total content and fonts (bytes)" => "Contenu et polices (octets)",
        "Form invocations" => "Appels de formulaires",
        "Indirect objects" => "Objets indirects",
        "Reference depth (levels)" => "Profondeur des références (niveaux)",
        "Cross-reference revisions" => "Révisions des références croisées",
        "Table span (rows or columns)" => "Étendue des cellules (lignes ou colonnes)",
        "Table rows" => "Lignes de tableau",
        "Table columns" => "Colonnes de tableau",
        "Table cells" => "Cellules de tableau",
        "Unicode mappings per CMap" => "Correspondances Unicode par CMap",
        "Newly failing" => "Nouveaux échecs",
        "Still failing" => "Échecs persistants",
        "Resolved" => "Résolus",
        "None" => "Aucun",
        "Safety limits changed between runs." => "Les limites de sécurité ont changé.",
        "The profile selection method changed." => "Le mode de sélection du profil a changé.",
        _ => label,
    }
}
