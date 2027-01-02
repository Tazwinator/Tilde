//! What the player knows of something that goes by another name in this word
//! database. "Nuestras" was a word of its own once and is a form of "nuestro"
//! now: whoever had learned it has learned "nuestro", and isn't taught it as
//! if it were new.
//!
//! The database says which words those are (its table `merged`). It happens
//! whenever progress is opened, as that may come from an older Tilde or out
//! of an old backup, and costs nothing once there is nothing left to move.

use crate::content::ContentDb;
use crate::deck::{self, Subject};
use crate::session;
use rusqlite::{params, Connection};

/// Set phrases that the database has in other words now. Phrases go by their
/// text, so it can't know what they were.
const REWORDED: &[(&str, &str)] =
    &[("tengo hambre", "tener hambre"), ("en torno", "en torno a"), ("dar vuelta", "dar la vuelta")];

/// Gives everything that is kept of such a word or phrase to the one it is
/// now. Says how many there were. To be run in a transaction.
pub fn carry_over(tx: &Connection, content: &ContentDb) -> rusqlite::Result<usize> {
    let mut moved = 0;
    for (old, new) in content.merged()? {
        let mut changed = usize::from(deck::hand_over(tx, &Subject::Word(old), &Subject::Word(new))?);
        changed += usize::from(deck::hand_over(tx, &session::articles::subject(old), &session::articles::subject(new))?);
        changed += tx.execute("UPDATE reviews SET word_id = ?2 WHERE word_id = ?1", params![old, new])?;
        // one that they typed in too stays theirs: then this one waits, as it
        // would for a word that has left the dictionary
        changed += tx.execute("UPDATE OR IGNORE own SET word_id = ?2 WHERE word_id = ?1", params![old, new])?;
        // a sentence that has both needs to say so once
        changed += tx.execute("UPDATE OR IGNORE mined_words SET word_id = ?2 WHERE word_id = ?1", params![old, new])?;
        tx.execute("DELETE FROM mined_words WHERE word_id = ?1", [old])?;
        moved += usize::from(changed > 0);
    }
    for (old, new) in REWORDED {
        // a text of their own goes by what they wrote
        let theirs: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM own WHERE word_id IS NULL AND es = ?1)", [old], |r| r.get(0))?;
        if !theirs && content.phrase_that_is(old).is_none() && content.phrase_that_is(new).is_some() {
            moved += usize::from(deck::hand_over(tx, &session::phrases::subject(old), &session::phrases::subject(new))?);
        }
    }
    Ok(moved)
}
