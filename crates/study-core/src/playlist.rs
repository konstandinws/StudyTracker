//! Playlist de vidéos YouTube, dans l'ordre d'ajout.
//!
//! Le lecteur (YouTube IFrame Player API) tourne dans l'interface ; ici on
//! garde seulement la liste : identifiant, titre, chaîne et durée une fois connue.

use rusqlite::{OptionalExtension, params};

use crate::error::{Error, Result};
use crate::model::TrackView;
use crate::store::Store;
use crate::time::Millis;

const MAX_TEXT_CHARS: usize = 200;

impl Store {
    pub fn playlist(&self) -> Result<Vec<TrackView>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, video_id, title, author, duration_ms FROM tracks ORDER BY position, id",
        )?;
        let tracks = stmt
            .query_map([], |row| {
                Ok(TrackView {
                    id: row.get(0)?,
                    video_id: row.get(1)?,
                    title: row.get(2)?,
                    author: row.get(3)?,
                    duration_ms: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(tracks)
    }

    /// Ajoute une vidéo à la fin de la playlist. Une vidéo n'y figure qu'une fois.
    pub fn add_track(&mut self, video_id: &str, title: &str, author: &str, now: Millis) -> Result<i64> {
        let video_id = video_id.trim();
        if !is_video_id(video_id) {
            return Err(Error::InvalidVideoId(video_id.to_string()));
        }
        let exists = self
            .conn
            .query_row("SELECT 1 FROM tracks WHERE video_id = ?1", [video_id], |_| Ok(()))
            .optional()?
            .is_some();
        if exists {
            return Err(Error::TrackExists);
        }
        let title = clean(title);
        let title = if title.is_empty() { format!("Vidéo {video_id}") } else { title };
        let position: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM tracks",
            [],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO tracks (video_id, title, author, position, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![video_id, title, clean(author), position, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_track(&mut self, id: i64) -> Result<()> {
        if self.conn.execute("DELETE FROM tracks WHERE id = ?1", [id])? == 0 {
            return Err(Error::TrackNotFound(id));
        }
        Ok(())
    }

    /// Note la durée d'une vidéo, apprise par le lecteur.
    pub fn set_track_duration(&mut self, id: i64, duration_ms: Millis) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE tracks SET duration_ms = ?1 WHERE id = ?2",
            params![duration_ms.max(0), id],
        )?;
        if changed == 0 {
            return Err(Error::TrackNotFound(id));
        }
        Ok(())
    }
}

/// Un identifiant YouTube : 11 caractères parmi A-Z, a-z, 0-9, « - » et « _ ».
fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn clean(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    fn titles(s: &Store) -> Vec<String> {
        s.playlist().unwrap().into_iter().map(|t| t.title).collect()
    }

    #[test]
    fn tracks_are_added_at_the_end_and_deleted() {
        let mut s = store();
        let a = s.add_track("dQw4w9WgXcQ", " Never Gonna ", "Rick Astley", 0).unwrap();
        s.add_track("jfKfPfyJRdk", "Lofi", "", 0).unwrap();
        assert_eq!(titles(&s), vec!["Never Gonna", "Lofi"]);
        let first = &s.playlist().unwrap()[0];
        assert_eq!(first.video_id, "dQw4w9WgXcQ");
        assert_eq!(first.author, "Rick Astley");
        assert_eq!(first.duration_ms, None, "durée inconnue avant la lecture");

        s.delete_track(a).unwrap();
        assert_eq!(titles(&s), vec!["Lofi"]);
        assert!(matches!(s.delete_track(a), Err(Error::TrackNotFound(_))));
    }

    #[test]
    fn a_video_is_only_added_once() {
        let mut s = store();
        s.add_track("dQw4w9WgXcQ", "A", "", 0).unwrap();
        assert!(matches!(s.add_track("dQw4w9WgXcQ", "A", "", 0), Err(Error::TrackExists)));
    }

    #[test]
    fn invalid_ids_are_rejected_and_empty_titles_replaced() {
        let mut s = store();
        for bad in ["", "trop-court", "beaucoup-trop-long", "dQw4w9WgXc!"] {
            assert!(matches!(s.add_track(bad, "x", "", 0), Err(Error::InvalidVideoId(_))), "{bad}");
        }
        s.add_track("dQw4w9WgXcQ", "  ", "", 0).unwrap();
        assert_eq!(titles(&s), vec!["Vidéo dQw4w9WgXcQ"]);
    }

    #[test]
    fn the_duration_is_kept_once_known() {
        let mut s = store();
        let a = s.add_track("dQw4w9WgXcQ", "A", "", 0).unwrap();
        s.set_track_duration(a, 213_000).unwrap();
        assert_eq!(s.playlist().unwrap()[0].duration_ms, Some(213_000));
        assert!(matches!(s.set_track_duration(999, 1), Err(Error::TrackNotFound(999))));
    }
}
