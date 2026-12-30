//! Messages to the player's phone, through their own ntfy server
//! (<https://docs.ntfy.sh/publish/>): what they would otherwise have to find
//! in the server's log. Only what needs them to know: nothing here reminds
//! anybody to practise.
//!
//! `deploy/tilde-update` sends its own with curl, because it has to be able
//! to say that this program doesn't start.

use std::time::Duration;

/// All of it together: connecting, sending and the answer.
const LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Ntfy {
    url: String,
    topic: String,
    token: String,
}

/// In simple Spanish, and the same in English under it: it is one more line
/// to learn from, but something is wrong, and that has to be understood.
#[derive(Clone)]
pub struct Message {
    pub title: &'static str,
    pub spanish: String,
    pub english: String,
}

impl Ntfy {
    /// What `TILDE_NTFY_URL` (without the topic), `TILDE_NTFY_TOPIC` and
    /// `TILDE_NTFY_TOKEN` say. `None`, and so no messages, unless all three
    /// are set.
    pub fn from_env() -> Option<Ntfy> {
        Ntfy::from_settings(|name| std::env::var(name).ok())
    }

    pub fn from_settings(setting: impl Fn(&str) -> Option<String>) -> Option<Ntfy> {
        let setting = |name| setting(name).filter(|value| !value.is_empty());
        Some(Ntfy {
            url: format!("{}/", setting("TILDE_NTFY_URL")?.trim_end_matches('/')),
            topic: setting("TILDE_NTFY_TOPIC")?,
            token: setting("TILDE_NTFY_TOKEN")?,
        })
    }

    /// Blocks until ntfy has it, or for `LIMIT`.
    pub fn send(&self, message: &Message) -> Result<(), String> {
        // JSON and not ntfy's headers, which mangle accents.
        let body = serde_json::json!({
            "topic": self.topic,
            "title": message.title,
            "message": format!("{}\n\n{}", message.spanish, message.english),
            "priority": 3,
        });
        // no proxy: it is an address at home
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(LIMIT)).proxy(None).build().into();
        agent
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Sends it from a thread of its own. Nobody waits for it, and if it
    /// doesn't arrive the log says so and nothing else happens.
    pub fn send_soon(&self, message: Message) {
        let ntfy = self.clone();
        let sending = std::thread::Builder::new().name("ntfy".into()).spawn(move || {
            if let Err(e) = ntfy.send(&message) {
                eprintln!("The message \"{}\" didn't reach ntfy: {e}", message.title);
            }
        });
        if let Err(e) = sending {
            eprintln!("No message to ntfy: {e}");
        }
    }
}

/// The progress file was damaged when Tilde started. `recovered` is when the
/// backup that took its place was made.
pub fn progress_damaged(recovered: Option<&str>) -> Message {
    let (spanish, english) = match recovered {
        Some(when) => (
            format!("Hemos recuperado tu copia de seguridad del {when}. Lo que jugaste después no está en la copia."),
            format!("Your progress file was damaged. Tilde has put back your backup from {when}. What you played after that isn't in it."),
        ),
        None => (
            "Empiezas con un progreso nuevo. Para recuperar el anterior, restaura una copia en Ajustes → Copias de seguridad.".into(),
            "Your progress file was damaged, so you have a fresh one. To get the old one back, restore a backup in Ajustes → Copias de seguridad.".into(),
        ),
    };
    Message {
        title: "Tu progreso estaba dañado",
        spanish: format!("{spanish} No hemos borrado nada."),
        english: format!("{english} Nothing was deleted."),
    }
}

/// The backup after a session couldn't be written, and why.
pub fn backup_failed(why: &str) -> Message {
    Message {
        title: "Tu copia de seguridad ha fallado",
        spanish: format!("La última copia automática no se pudo guardar. {why}"),
        english: "The automatic backup after your last session couldn't be saved. Ajustes shows why, until one works again.".into(),
    }
}

/// For `tilde-server test-message`.
pub fn test() -> Message {
    Message {
        title: "Tilde llega a tu móvil",
        spanish: "Esto es una prueba. Los mensajes sobre tu progreso llegarán así.".into(),
        english: "This is a test. Messages about your progress will arrive like this one.".into(),
    }
}
