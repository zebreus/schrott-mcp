//! Operationally grounded notices with a configurable public operator name.
//! Contact and hosting facts are supplied by the operator, not inferred.

use axum::{extract::State, response::Response};

use super::pages::{esc, layout};
use crate::{respond, state::AppState};

#[derive(Clone)]
pub struct LegalInfo {
    pub operator_name: String,
    pub operator_address: String,
    pub contact_email: String,
    pub hosting_provider: String,
    pub hosting_country: String,
    pub hosting_verified: bool,
    pub backup_days: Option<u16>,
    pub backup_retention_verified: bool,
    pub logging_verified: bool,
}

impl Default for LegalInfo {
    fn default() -> Self {
        Self::from_lookup(|_| None)
    }
}

impl LegalInfo {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let value = |key| lookup(key).unwrap_or_default().trim().to_owned();
        Self {
            operator_name: lookup("SITE_OPERATOR_NAME")
                .unwrap_or_else(|| "Schrottindex-Team".to_owned())
                .trim()
                .to_owned(),
            operator_address: value("SITE_OPERATOR_ADDRESS"),
            contact_email: value("SITE_CONTACT_EMAIL"),
            hosting_provider: value("SITE_HOSTING_PROVIDER"),
            hosting_country: value("SITE_HOSTING_COUNTRY"),
            hosting_verified: value("SITE_HOSTING_VERIFIED") == "true",
            backup_days: lookup("SITE_BACKUP_RETENTION_DAYS")
                .unwrap_or_else(|| "30".to_owned())
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|n| *n > 0),
            backup_retention_verified: value("SITE_BACKUP_RETENTION_VERIFIED") == "true",
            logging_verified: value("SITE_PRIVACY_LOGGING_VERIFIED") == "true",
        }
    }

    pub fn ready(&self) -> bool {
        [
            &self.operator_name,
            &self.operator_address,
            &self.hosting_provider,
            &self.hosting_country,
        ]
        .iter()
        .all(|s| !s.is_empty())
            && self.contact_email.contains('@')
            && !self.contact_email.contains(['\r', '\n', ' '])
            && self.backup_days.is_some()
            && self.hosting_verified
            && self.backup_retention_verified
            && self.logging_verified
    }

    fn identity(&self) -> String {
        let field = |s: &str| {
            if s.is_empty() {
                "Noch nicht hinterlegt".to_owned()
            } else {
                esc(s)
            }
        };
        format!(
            "<h2>Betreiber und Kontakt</h2>\
             <p>Betreiber: {}<br>Anschrift: {}</p><p>Kontakt und Datenschutzanfragen: {}</p>",
            field(&self.operator_name),
            field(&self.operator_address),
            field(&self.contact_email)
        )
    }

    fn draft_notice(&self) -> &'static str {
        if self.ready() {
            ""
        } else {
            "<div class=\"err\"><b>Entwurf: Betreiberangaben und Betriebskonfiguration noch unvollständig.</b> \
             Vor Veröffentlichung müssen Name, ladungsfähige Anschrift, Kontakt, Hosting, \
             Backupfrist und datensparsame Proxy-Protokollierung bestätigt werden. \
             Diese Seite ist noch keine abschließend ausgefüllte Datenschutzerklärung.</div>"
        }
    }
}

pub fn privacy_page(base: &str, info: &LegalInfo) -> String {
    let hosting = if info.hosting_provider.is_empty() || info.hosting_country.is_empty() {
        "Hostinganbieter und Verarbeitungsland sind noch zu ergänzen.".to_owned()
    } else if !info.hosting_verified {
        format!(
            "Vorläufige, nicht bestätigte Hostingangabe: {}; {}. Anbieter und tatsächlicher \
             Verarbeitungsstandort müssen noch geprüft werden.",
            esc(&info.hosting_provider),
            esc(&info.hosting_country)
        )
    } else {
        format!(
            "Hostinganbieter: {}; Verarbeitungsland: {}.",
            esc(&info.hosting_provider),
            esc(&info.hosting_country)
        )
    };
    let backups = match info.backup_days {
        Some(days) if info.backup_retention_verified => format!(
            "Rollierende Backups werden nach spätestens {days} Tagen gelöscht; bei einer \
             Wiederherstellung sind zwischenzeitliche Löschungen erneut anzuwenden."
        ),
        Some(days) => format!(
            "Vorgesehene Backup-Aufbewahrung: {days} Tage. Die technische Umsetzung und die \
             Bereinigung vorhandener Kopien sind noch nicht bestätigt; diese Zielvorgabe \
             ist keine Zusicherung einer bereits durchgesetzten Löschfrist."
        ),
        None => "Die Aufbewahrungsfrist vorhandener Backups muss der Betreiber noch festlegen \
                 und technisch umsetzen."
            .to_owned(),
    };
    let proxy = if info.logging_verified {
        "Für diese Website sind identifizierende Proxy-Zugriffsprotokolle deaktiviert; \
         auch Proxy-Fehlerprotokolle mit IP-Adressen oder vollständigen URLs werden nicht geführt."
    } else {
        "Die datensparsame Proxy-Konfiguration ist noch nicht bestätigt. Bestehende \
         Webserver-Protokolle können insbesondere IP-Adressen, Zeitstempel, Browserdaten \
         und aufgerufene URLs enthalten. Vor Veröffentlichung sind Konfiguration, Zugriff \
         und Aufbewahrungsfristen zu prüfen und diese Angabe zu vervollständigen."
    };
    let body = format!(
        r#"<h1>Datenschutzhinweise</h1><p>Stand: 08.12.2026</p>{draft}{identity}
<h2>1. Grundsatz und Rechtsgrundlagen</h2>
<p>Schrottindex stellt recherchierte Händler-, Material- und Preisdaten bereit. Wir erheben
für die Registrierung weder Klarnamen noch E-Mail-Adresse, Telefonnummer oder Anschrift.
Bitte wähle einen frei erfundenen Benutzernamen. Pseudonymisierte Kontodaten bleiben
personenbezogene Daten im Sinne der DSGVO; wir behaupten keine vollständige Anonymität.</p>
<p>Die für Konto, Anmeldung und angefragte Funktionen erforderliche Verarbeitung beruht auf
Art. 6 Abs. 1 lit. b DSGVO. Betriebssicherheit, Missbrauchsabwehr sowie die nachvollziehbare
Recherche und Berichtigung geschäftlicher Verzeichnisdaten beruhen auf Art. 6 Abs. 1 lit. f DSGVO.
Gesetzlich erforderliche Verarbeitung erfolgt nach Art. 6 Abs. 1 lit. c DSGVO.
Nicht erforderliches Tracking oder Werbung setzen wir nicht ein.</p>
<h2>2. Konto und Zugangsdaten</h2>
<p>Benutzername und Passwort werden bei der Anmeldung verschlüsselt über HTTPS übertragen
und kurzfristig zur Prüfung verarbeitet. Den Benutzernamen speichern wir ausschließlich als
installationsgebundenen HMAC-SHA-256-Lookup mit separat geschütztem Schlüssel; das Passwort
als Argon2id-Hash mit zufälligem Salt. Gespeichert werden außerdem eine interne Kontonummer,
die Bestätigung professioneller Datennutzung und der Erstellungszeitpunkt.</p>
<p>Sitzungs-, OAuth- und persönliche Zugriffstoken werden in der Kontodatenbank nur gehasht
gespeichert. Dazu kommen notwendige Kontozuordnungen, OAuth-Client-/Berechtigungsangaben,
Ablaufzeiten sowie bei persönlichen Token Präfix, Erstellungs- und letzter Nutzungszeitpunkt.
Frei eingegebene Token-Namen werden nicht gespeichert. Cookies enthalten technisch notwendige
Sitzungskennungen; CSRF- und einmalige Anzeigeinformationen werden vorübergehend im Arbeitsspeicher gehalten.</p>
<h2>3. Verbindungen und Protokollierung</h2>
<p>Bei jedem Internetzugriff wird die IP-Adresse für die technische Verbindung verarbeitet.
Die Anwendung legt keine nutzerbezogenen Zugriffsprofile an und protokolliert weder Benutzernamen,
IP-Adressen, Zugangsdaten, SQL-Text, Feedbacktext noch vollständige Anfrage-URLs.
MCP-Diagnosen bestehen aus festen Methodenkategorien, Erfolg/Fehler und Laufzeit.
Technische Erfassungsprotokolle betreffen Händlerquellen, nicht das Nutzungsverhalten von Konten.</p>
<p>{proxy}</p>
<h2>4. Abfragen, Downloadlinks und Rückmeldungen</h2>
<p>Wir speichern keine Chatverläufe. Ein angebundener Assistent kann uns aber die von ihm erzeugte
SQL-Abfrage oder eine ausdrücklich beauftragte Rückmeldung übermitteln. SQL-Ergebnisse werden
für Downloadlinks bis zu sieben Tage zwischengespeichert, ohne Kontozuordnung. Wer einen solchen
Link kennt, kann das Ergebnis abrufen. Auch SQL-Literale können im Ergebnis erscheinen:
Bitte übermittle keine unnötigen persönlichen Daten und teile Links entsprechend vorsichtig.</p>
<p>Rückmeldungen zu Datenproblemen enthalten Schweregrad, Text, optionale Details und Erstellungszeit,
jedoch keine Kontozuordnung. Freitext kann dennoch personenbezogene Daten enthalten. Beschränke ihn
auf die zur Prüfung nötigen Angaben; Zugangsdaten und private Kontaktdaten gehören nicht hinein.
Notwendige Korrespondenz zur Bearbeitung von Anfragen wird ebenfalls verarbeitet.</p>
<h2>5. Öffentliche Händlerdaten</h2>
<p>Das Verzeichnis enthält geschäftliche Namen, Anschriften, Telefonnummern, E-Mail-Adressen,
Websites, Leistungen und Preisbeobachtungen aus Betreiberseiten, öffentlichen Registern,
amtlichen Veröffentlichungen und dokumentierter Recherche. Insbesondere bei Einzelunternehmen
können diese Angaben Personen identifizieren. Sie dienen der Auffindbarkeit und sachlichen
Darstellung von Betrieben, nicht der privaten Profilbildung. Quellen und Zeitbezug werden
nach Möglichkeit dokumentiert. Betroffene können Berichtigung, Einschränkung oder Löschung
nach den gesetzlichen Voraussetzungen verlangen und berechtigten Interessen widersprechen.</p>
<h2>6. Empfänger und verbundene Assistenten</h2>
<p>{hosting} Soweit erforderlich erfolgt Hosting im Rahmen einer Auftragsverarbeitung.
Zugriff erhalten nur berechtigte Betreiber beziehungsweise technisch notwendige Dienstleister.
Wir verkaufen keine Kontodaten. Bei behördlichen oder gesetzlichen Pflichten kann eine
entsprechende Offenlegung erforderlich sein.</p>
<p>Wenn du ChatGPT oder einen anderen MCP-Host verbindest, verarbeitet dessen Anbieter die
von dir dort eingegebenen Informationen und die abgerufenen Werkzeugergebnisse nach eigenen
Bedingungen. Eine OAuth-Freigabe ersetzt nicht dessen Datenschutzhinweise. Bei Übermittlungen
in Drittländer sind die dafür geltenden gesetzlichen Voraussetzungen und die Angaben des
jeweiligen Anbieters zu beachten.</p>
<h2>7. Aufbewahrung</h2>
<p>Kontodaten bleiben bis zur Kontolöschung im Dashboard oder auf berechtigte Anfrage gespeichert, soweit keine gesetzlichen Pflichten
entgegenstehen. Persönliche Token bleiben bis zum Widerruf bestehen. Sitzungen und OAuth-Refresh-Token
laufen spätestens nach 30 Tagen, Access-Token nach einer Stunde und Autorisierungscodes nach
zehn Minuten ab. Abgelaufene Authentisierungsdaten und Ergebnisdownloads werden regelmäßig
automatisch bereinigt, spätestens im nächsten stündlichen Bereinigungslauf.
Rückmeldungen werden nach 90 Tagen gelöscht. Daraus verifizierte, sachliche Händlerkorrekturen
können als Teil der Verzeichnisdokumentation weiterbestehen.</p>
<p>Die Löschung entfernt Datensätze aus dem aktiven Datenbestand. Die Bereinigung älterer
SQLite-WAL-Seiten wird anschließend versucht; noch aktive Datenbankleser können sie verzögern.
Ausstehende Bereinigungen werden gespeichert und bei der regelmäßigen Wartung beziehungsweise
nach einem Neustart erneut versucht. Dies ist von der Aufbewahrung externer Backups zu unterscheiden.</p>
<p>{backups} Bereits vor der Umstellung angelegte Backups oder Protokolle werden durch das
Hashen aktueller Kontodaten nicht rückwirkend anonymisiert; sie sind gesondert zugriffsgeschützt
und nach der geltenden Löschfrist zu entfernen.</p>
<h2>8. Deine Rechte</h2>
<p>Du hast nach den gesetzlichen Voraussetzungen Rechte auf Auskunft, Berichtigung, Löschung,
Einschränkung der Verarbeitung und Datenübertragbarkeit. Einer auf berechtigte Interessen
gestützten Verarbeitung kannst du aus Gründen deiner besonderen Situation widersprechen.
Eine gegebenenfalls erteilte Einwilligung kannst du mit Wirkung für die Zukunft widerrufen.
Du kannst dich bei einer Datenschutzaufsichtsbehörde beschweren, insbesondere an deinem
Aufenthaltsort, Arbeitsplatz oder am Ort des vermuteten Verstoßes.</p>
<p>Für Kontoanfragen nutze den oben genannten Kontakt und gegebenenfalls deine im Dashboard
angezeigte Kontonummer. Wir können einen angemessenen Nachweis der Kontoberechtigung verlangen.
Übermittle niemals dein Passwort oder Zugriffstoken per E-Mail. Pseudonymisierung kann die
Zuordnung frei formulierter, nicht kontoverknüpfter Rückmeldungen erschweren.</p>
<p><a href="/terms">Nutzungsbedingungen</a> · <a href="/support">Support</a></p>"#,
        draft = info.draft_notice(),
        identity = info.identity(),
    );
    layout(
        "Datenschutz",
        "Datenschutz und datensparsame Kontoführung bei Schrottindex.",
        &format!("{base}/privacy"),
        None,
        None,
        &body,
    )
}

pub fn terms_page(base: &str, info: &LegalInfo) -> String {
    let body = format!(
        r#"<h1>Nutzungsbedingungen</h1><p>Stand: 08.12.2026</p>{}{}
<h2>1. Angebot und Zugang</h2><p>Schrottindex bietet ein recherchiertes Verzeichnis deutscher
Schrott- und Wertstoffbetriebe sowie Material- und Preisbeobachtungen über Website und MCP.
Das derzeit kostenlose Konto richtet sich an professionelle Datennutzer. Ein Plugin-Download
ist keine Zusage einer Aufnahme in den öffentlichen Plugin-Katalog eines Drittanbieters.</p>
<h2>2. Konto und Sicherheit</h2><p>Wähle ein Pseudonym und ein eigenes, sicheres Passwort.
Halte Zugangsdaten und Token geheim, widerrufe kompromittierte Token und nutze nur berechtigte
Konten. Benutzername und Passwort werden nicht im Klartext gespeichert. Eine Wiederherstellung
über eine Konto-E-Mail ist nicht vorgesehen; bewahre deine Zugangsdaten selbst sicher auf.</p>
<h2>3. Bedeutung der Daten</h2><p>Preise sind dokumentierte Beobachtungen, keine verbindlichen
Angebote, Auszahlungsgarantien oder vollständigen Marktübersichten. Sorte, Reinheit, Menge,
Einheit, Steuerbehandlung, Gültigkeitszeitraum und Kundenbedingungen können abweichen.
Prüfe Quelle und Preisstand und bestätige Annahme, Öffnungszeiten und Konditionen vor einer
Anfahrt oder geschäftlichen Entscheidung beim jeweiligen Betrieb. Fehlende Angaben bedeuten
unbekannt, nicht kostenlose Leistung, Ablehnung oder Nullpreis.</p>
<h2>4. Zulässige Nutzung</h2><p>Nutze die Daten zur rechtmäßigen Recherche und kennzeichne
Quellen, Zeitbezug und Unsicherheit bei einer Weitergabe. Beachte Rechte Dritter und
Datenschutzrecht; die Bereitstellung über MCP überträgt keine fremden Urheber- oder Datenbankrechte.
Die Softwarelizenz des Quellcodes ist keine pauschale Lizenz für alle zugrundeliegenden Inhalte.
Unterlasse Angriffe, unberechtigte Zugriffe, Umgehung technischer Limits und vermeidbare
Überlastung. Formuliere effiziente, begrenzte SQL-Abfragen; es sind ausschließlich lesende
Abfragen des öffentlichen Datenbestands gestattet.</p>
<h2>5. Rückmeldungen und Drittanbieter</h2><p>Übermittle sachliche Hinweise mit überprüfbaren Quellen
und nur den dafür nötigen Angaben. Rückmeldungen werden geprüft, nicht ungeprüft als Korrektur
übernommen. Für ChatGPT, andere MCP-Hosts und verlinkte Händlerseiten gelten zusätzlich deren
eigene Bedingungen. Ihre Verfügbarkeit oder Antworten stehen nicht unter unserer Kontrolle.</p>
<h2>6. Verfügbarkeit, Haftung und Beendigung</h2><p>Wir bemühen uns um korrekte und aktuelle Daten,
können aber keine lückenlose Abdeckung oder ununterbrochene Verfügbarkeit zusagen.
Die gesetzlichen Haftungsregeln und zwingenden Rechte bleiben unberührt.
Wartung, Sicherheitsmaßnahmen und nachvollziehbare Missbrauchsfälle können eine zeitweise
Begrenzung des Zugangs erforderlich machen. Du kannst die Nutzung jederzeit einstellen und
dein Konto im Dashboard mit Passwortbestätigung löschen oder eine berechtigte Löschanfrage stellen.
Änderungen dieser Bedingungen werden mit einem neuen Stand auf dieser Seite veröffentlicht;
gesetzlich erforderliche Informationen oder Zustimmungen bleiben davon unberührt.</p>
<p><a href="/privacy">Datenschutz</a> · <a href="/support">Support</a></p>"#,
        info.draft_notice(),
        info.identity()
    );
    layout(
        "Nutzungsbedingungen",
        "Bedingungen für Website, MCP und Plugin von Schrottindex.",
        &format!("{base}/terms"),
        None,
        None,
        &body,
    )
}

pub fn support_page(base: &str, info: &LegalInfo) -> String {
    let body = format!(
        "<h1>Support</h1>{}{}<p>Für technische Probleme, Datenschutz- und Kontoanfragen nutze \
         den Betreiberkontakt. Sende keine Passwörter oder Zugriffstoken. Datenfehler kannst du \
         nach Anmeldung ausdrücklich über <code>schrott_feedback</code> mit Händler-Slug und Quelle melden.</p>\
         <p>Öffentliche Softwarefehler können im \
         <a href=\"https://github.com/zebreus/schrott-mcp/issues\">GitHub-Repository</a> gemeldet werden. \
         Dort keine privaten Konto- oder Personendaten veröffentlichen.</p>\
         <p><a href=\"/privacy\">Datenschutz</a> · <a href=\"/terms\">Nutzungsbedingungen</a></p>",
        info.draft_notice(), info.identity()
    );
    layout(
        "Support",
        "Kontakt und Hilfe zu Schrottindex.",
        &format!("{base}/support"),
        None,
        None,
        &body,
    )
}

pub async fn privacy(State(state): State<AppState>) -> Response {
    respond::html(privacy_page(&state.base_url, &state.legal))
}

pub async fn terms(State(state): State<AppState>) -> Response {
    respond::html(terms_page(&state.base_url, &state.legal))
}

pub async fn support(State(state): State<AppState>) -> Response {
    respond::html(support_page(&state.base_url, &state.legal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_pages_remain_drafts_without_contact_and_operational_details() {
        let info = LegalInfo::default();
        assert!(!info.ready());
        for page in [
            privacy_page("https://test.example", &info),
            terms_page("https://test.example", &info),
        ] {
            assert!(page.contains("Entwurf"));
            assert!(page.contains("Noch nicht hinterlegt"));
        }
        let page = privacy_page("https://test.example", &info);
        assert!(page.contains("personenbezogene Daten"));
        assert!(page.contains("Webserver-Protokolle"));
        assert!(page.contains("Einzelunternehmen"));
    }

    #[test]
    fn operator_input_is_escaped_and_readiness_requires_operational_confirmation() {
        let mut info = LegalInfo {
            operator_name: "<script>operator</script>".into(),
            operator_address: "Example street".into(),
            contact_email: "privacy@example.test".into(),
            hosting_provider: "Example host".into(),
            hosting_country: "Deutschland".into(),
            hosting_verified: true,
            backup_days: Some(30),
            backup_retention_verified: true,
            logging_verified: false,
        };
        assert!(!info.ready());
        info.logging_verified = true;
        assert!(info.ready());
        let page = privacy_page("https://test.example", &info);
        assert!(!page.contains("<script>operator"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(!page.contains("Entwurf"));
        assert!(page.contains("30 Tagen"));
    }

    #[test]
    fn operator_name_is_used_directly_without_inventing_contact_details() {
        let info = LegalInfo::default();
        assert_eq!(info.operator_name, "Schrottindex-Team");
        assert!(info.operator_address.is_empty());
        assert!(info.contact_email.is_empty());
        assert_eq!(info.backup_days, Some(30));
        assert!(!info.ready());
        let page = privacy_page("https://test.example", &info);
        assert!(page.contains("Betreiber: Schrottindex-Team"));
        assert!(!page.contains("kein rechtlicher Betreibername"));
        assert!(!page.contains("Projektbezeichnung"));
        assert!(page.contains("Anschrift: Noch nicht hinterlegt"));
        assert!(page.contains("Vorgesehene Backup-Aufbewahrung: 30 Tage"));
        assert!(!page.contains("Backups werden nach spätestens"));
    }

    #[test]
    fn confirmed_hosting_does_not_finalize_other_draft_details() {
        let settings: std::collections::HashMap<_, _> =
            include_str!("../../../../ops/site.env.example")
                .lines()
                .filter(|line| !line.trim().starts_with('#'))
                .filter_map(|line| line.split_once('='))
                .collect();
        let info = LegalInfo::from_lookup(|key| settings.get(key).map(|s| (*s).to_owned()));
        assert_eq!(info.operator_name, "Schrottindex-Team");
        assert!(info.operator_address.is_empty());
        assert!(info.contact_email.is_empty());
        assert_eq!(info.backup_days, Some(30));
        assert!(info.hosting_verified);
        assert!(!info.backup_retention_verified);
        assert!(!info.ready());
        let page = privacy_page("https://test.example", &info);
        assert!(page.contains("Hostinganbieter: Hetzner; Verarbeitungsland: Deutschland."));
        assert!(!page.contains("nicht bestätigte Hostingangabe"));
        assert!(page.contains("keine Zusicherung einer bereits durchgesetzten Löschfrist"));
        assert!(page.contains("Entwurf"));
    }

    #[test]
    fn unverified_hosting_is_still_described_as_tentative() {
        let info = LegalInfo {
            hosting_provider: "Unconfirmed host".into(),
            hosting_country: "Deutschland".into(),
            ..Default::default()
        };
        assert!(!info.hosting_verified);
        let page = privacy_page("https://test.example", &info);
        assert!(page.contains("nicht bestätigte Hostingangabe: Unconfirmed host; Deutschland"));
        assert!(page.contains("Entwurf"));
    }

    #[test]
    fn fully_populated_details_still_require_independent_verification() {
        let mut info = LegalInfo {
            operator_name: "Test entity".into(),
            operator_address: "Test address".into(),
            contact_email: "test@example.test".into(),
            hosting_provider: "Test host".into(),
            hosting_country: "Deutschland".into(),
            hosting_verified: false,
            backup_days: Some(30),
            backup_retention_verified: true,
            logging_verified: true,
        };
        assert!(!info.ready());
        info.hosting_verified = true;
        info.backup_retention_verified = false;
        assert!(!info.ready());
        info.backup_retention_verified = true;
        assert!(info.ready());
    }

    #[test]
    fn invalid_explicit_backup_settings_do_not_fall_back_to_a_valid_period() {
        for value in ["", "0", "not-a-number", "65536"] {
            let info = LegalInfo::from_lookup(|key| {
                (key == "SITE_BACKUP_RETENTION_DAYS").then(|| value.to_owned())
            });
            assert_eq!(info.backup_days, None);
            assert!(!info.ready());
        }
    }
}
