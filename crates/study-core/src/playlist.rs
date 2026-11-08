//! Musique : les playlists de l'utilisateur et leurs sons.
//!
//! Un son appartient à une playlist, ou à « Mes sons » (`playlist_id` NULL), la liste
//! de départ. Il est désigné par une URI : « youtube:<id> » pour une vidéo YouTube,
//! « spotify:track:<id> », « spotify:album:<id> »… pour Spotify.
//! Les lecteurs (YouTube, Spotify) tournent dans l'interface ; ici on garde les listes.

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Error, Result};
use crate::model::{Music, PlaylistView, TrackView};
use crate::store::Store;
use crate::time::Millis;

const MAX_TEXT_CHARS: usize = 200;
const MAX_URL_CHARS: usize = 500;

/// Contenus Spotify acceptés.
const SPOTIFY_KINDS: &[&str] = &["track", "album", "playlist", "episode", "show", "artist"];

impl Store {
    /// Toutes les playlists et tous les sons.
    pub fn music(&self) -> Result<Music> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM playlists ORDER BY position, id")?;
        let playlists = stmt
            .query_map([], |row| {
                Ok(PlaylistView {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT id, playlist_id, uri, title, author, thumbnail_url, duration_ms
             FROM tracks ORDER BY playlist_id, position, id",
        )?;
        let tracks = stmt
            .query_map([], |row| {
                Ok(TrackView {
                    id: row.get(0)?,
                    playlist_id: row.get(1)?,
                    uri: row.get(2)?,
                    title: row.get(3)?,
                    author: row.get(4)?,
                    thumbnail_url: row.get(5)?,
                    duration_ms: row.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(Music { playlists, tracks })
    }

    // ------------------------------------------------------------------
    // Playlists
    // ------------------------------------------------------------------

    /// Crée une playlist vide, à la fin de la liste des playlists.
    pub fn create_playlist(&mut self, name: &str, now: Millis) -> Result<i64> {
        let name = clean_name(name)?;
        let position: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM playlists",
            [],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO playlists (name, position, created_at) VALUES (?1, ?2, ?3)",
            params![name, position, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&mut self, id: i64, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        let changed = self
            .conn
            .execute("UPDATE playlists SET name = ?1 WHERE id = ?2", params![name, id])?;
        if changed == 0 {
            return Err(Error::PlaylistNotFound(id));
        }
        Ok(())
    }

    /// Supprime une playlist et ses sons.
    pub fn delete_playlist(&mut self, id: i64) -> Result<()> {
        if self.conn.execute("DELETE FROM playlists WHERE id = ?1", [id])? == 0 {
            return Err(Error::PlaylistNotFound(id));
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Sons
    // ------------------------------------------------------------------

    /// Ajoute un son à la fin d'une liste (`None` : « Mes sons »).
    /// Un même son peut être dans plusieurs listes, mais une seule fois par liste.
    pub fn add_track(
        &mut self,
        playlist_id: Option<i64>,
        uri: &str,
        title: &str,
        author: &str,
        thumbnail_url: Option<&str>,
        now: Millis,
    ) -> Result<i64> {
        let uri = uri.trim();
        if !is_track_uri(uri) {
            return Err(Error::InvalidTrackUri(uri.to_string()));
        }
        if let Some(id) = playlist_id {
            ensure_playlist(&self.conn, id)?;
        }
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM tracks WHERE playlist_id IS ?1 AND uri = ?2",
                params![playlist_id, uri],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if exists {
            return Err(Error::TrackExists);
        }
        let title = clean(title, MAX_TEXT_CHARS);
        let title = if title.is_empty() { "Sans titre".to_string() } else { title };
        // Seules les images en https sont gardées (elles sont affichées telles quelles).
        let thumbnail = thumbnail_url
            .map(|url| clean(url, MAX_URL_CHARS))
            .filter(|url| url.starts_with("https://"));
        let position: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM tracks WHERE playlist_id IS ?1",
            [playlist_id],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO tracks (playlist_id, uri, title, author, thumbnail_url, position, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                playlist_id,
                uri,
                title,
                clean(author, MAX_TEXT_CHARS),
                thumbnail,
                position,
                now
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_track(&mut self, id: i64) -> Result<()> {
        if self.conn.execute("DELETE FROM tracks WHERE id = ?1", [id])? == 0 {
            return Err(Error::TrackNotFound(id));
        }
        Ok(())
    }

    /// Range les sons d'une liste (`None` : « Mes sons ») dans l'ordre de `ids`.
    /// Les sons de la liste absents de `ids` gardent leur ordre, après ceux-ci ;
    /// les ids d'autres listes sont ignorés.
    pub fn reorder_tracks(&mut self, playlist_id: Option<i64>, ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        if let Some(id) = playlist_id {
            ensure_playlist(&tx, id)?;
        }
        let current: Vec<i64> = tx
            .prepare("SELECT id FROM tracks WHERE playlist_id IS ?1 ORDER BY position, id")?
            .query_map([playlist_id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;

        let mut order: Vec<i64> = Vec::with_capacity(current.len());
        for &id in ids.iter().chain(&current) {
            if current.contains(&id) && !order.contains(&id) {
                order.push(id);
            }
        }
        for (index, id) in order.iter().enumerate() {
            tx.execute(
                "UPDATE tracks SET position = ?1 WHERE id = ?2",
                params![index as i64 + 1, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Note la durée d'un son, apprise par le lecteur (pour toutes les listes où il est).
    pub fn set_track_duration(&mut self, id: i64, duration_ms: Millis) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE tracks SET duration_ms = ?1
             WHERE uri = (SELECT uri FROM tracks WHERE id = ?2)",
            params![duration_ms.max(0), id],
        )?;
        if changed == 0 {
            return Err(Error::TrackNotFound(id));
        }
        Ok(())
    }
}

fn ensure_playlist(conn: &Connection, id: i64) -> Result<()> {
    conn.query_row("SELECT 1 FROM playlists WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .ok_or(Error::PlaylistNotFound(id))
}

/// « youtube:<11 caractères> » ou « spotify:<type>:<22 caractères> ».
fn is_track_uri(uri: &str) -> bool {
    if let Some(id) = uri.strip_prefix("youtube:") {
        return id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    }
    if let Some((kind, id)) = uri.strip_prefix("spotify:").and_then(|rest| rest.split_once(':')) {
        return SPOTIFY_KINDS.contains(&kind)
            && id.len() == 22
            && id.bytes().all(|b| b.is_ascii_alphanumeric());
    }
    false
}

fn clean(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

fn clean_name(name: &str) -> Result<String> {
    let name = clean(name, MAX_TEXT_CHARS);
    if name.is_empty() {
        return Err(Error::EmptyPlaylistName);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RICK: &str = "youtube:dQw4w9WgXcQ";
    const ZOO: &str = "youtube:jNQXAC9IVRw";
    const SPOTIFY_TRACK: &str = "spotify:track:4cOdK2wGLETKBW3PvgPWqT";

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    /// Titres d'une liste, dans l'ordre.
    fn titles(s: &Store, list: Option<i64>) -> Vec<String> {
        s.music()
            .unwrap()
            .tracks
            .into_iter()
            .filter(|t| t.playlist_id == list)
            .map(|t| t.title)
            .collect()
    }

    #[test]
    fn sounds_are_added_at_the_end_of_their_list_and_deleted() {
        let mut s = store();
        let a = s.add_track(None, RICK, " Never Gonna ", "Rick Astley", None, 0).unwrap();
        s.add_track(None, SPOTIFY_TRACK, "Spotify", "", Some("https://i.scdn.co/x"), 0)
            .unwrap();
        assert_eq!(titles(&s, None), vec!["Never Gonna", "Spotify"]);
        let music = s.music().unwrap();
        assert_eq!(music.tracks[0].author, "Rick Astley");
        assert_eq!(music.tracks[0].thumbnail_url, None, "YouTube : déduite de l'URI");
        assert_eq!(music.tracks[1].thumbnail_url.as_deref(), Some("https://i.scdn.co/x"));
        assert_eq!(music.tracks[0].duration_ms, None, "durée inconnue avant la lecture");

        s.delete_track(a).unwrap();
        assert_eq!(titles(&s, None), vec!["Spotify"]);
        assert!(matches!(s.delete_track(a), Err(Error::TrackNotFound(_))));
    }

    #[test]
    fn playlists_keep_their_own_sounds() {
        let mut s = store();
        let jazz = s.create_playlist("  Jazz ", 0).unwrap();
        let lofi = s.create_playlist("Lofi", 0).unwrap();
        s.add_track(None, RICK, "Rick (mes sons)", "", None, 0).unwrap();
        s.add_track(Some(jazz), RICK, "Rick (jazz)", "", None, 0).unwrap();
        s.add_track(Some(jazz), ZOO, "Zoo", "", None, 0).unwrap();

        let names: Vec<String> = s.music().unwrap().playlists.into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["Jazz", "Lofi"]);
        assert_eq!(titles(&s, None), vec!["Rick (mes sons)"]);
        assert_eq!(titles(&s, Some(jazz)), vec!["Rick (jazz)", "Zoo"], "un son peut être dans plusieurs listes");
        assert!(titles(&s, Some(lofi)).is_empty());

        assert!(matches!(
            s.add_track(Some(jazz), RICK, "x", "", None, 0),
            Err(Error::TrackExists)
        ), "mais une seule fois par liste");
        assert!(matches!(
            s.add_track(Some(999), RICK, "x", "", None, 0),
            Err(Error::PlaylistNotFound(999))
        ));
    }

    #[test]
    fn playlists_can_be_renamed_and_deleted_with_their_sounds() {
        let mut s = store();
        let jazz = s.create_playlist("Jazz", 0).unwrap();
        s.add_track(Some(jazz), RICK, "Rick", "", None, 0).unwrap();
        s.add_track(None, ZOO, "Zoo", "", None, 0).unwrap();

        s.rename_playlist(jazz, " Jazz du soir ").unwrap();
        assert_eq!(s.music().unwrap().playlists[0].name, "Jazz du soir");
        assert!(matches!(s.rename_playlist(jazz, "  "), Err(Error::EmptyPlaylistName)));
        assert!(matches!(s.create_playlist("", 0), Err(Error::EmptyPlaylistName)));

        s.delete_playlist(jazz).unwrap();
        let music = s.music().unwrap();
        assert!(music.playlists.is_empty());
        assert_eq!(titles(&s, None), vec!["Zoo"], "« Mes sons » ne bouge pas");
        assert_eq!(music.tracks.len(), 1, "les sons de la playlist sont partis avec elle");
        assert!(matches!(s.delete_playlist(jazz), Err(Error::PlaylistNotFound(_))));
    }

    #[test]
    fn only_youtube_and_spotify_uris_are_accepted() {
        let mut s = store();
        for bad in [
            "",
            "dQw4w9WgXcQ",
            "youtube:trop-court",
            "youtube:dQw4w9WgXc!",
            "spotify:track:trop-court",
            "spotify:user:4cOdK2wGLETKBW3PvgPWqT",
            "spotify:track:4cOdK2wGLETKBW3PvgPWq-",
        ] {
            assert!(
                matches!(s.add_track(None, bad, "x", "", None, 0), Err(Error::InvalidTrackUri(_))),
                "{bad}"
            );
        }
        for good in [
            "spotify:album:4LH4d3cOWNNsVw41Gqt2kv",
            "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
        ] {
            s.add_track(None, good, "x", "", None, 0).unwrap();
        }
        // Une image qui n'est pas en https est ignorée
        s.add_track(None, RICK, "x", "", Some("javascript:alert(1)"), 0).unwrap();
        assert_eq!(s.music().unwrap().tracks[2].thumbnail_url, None);
    }

    #[test]
    fn sounds_can_be_reordered_within_their_list() {
        let mut s = store();
        let jazz = s.create_playlist("Jazz", 0).unwrap();
        let a = s.add_track(None, RICK, "A", "", None, 0).unwrap();
        let b = s.add_track(None, ZOO, "B", "", None, 0).unwrap();
        let c = s.add_track(None, SPOTIFY_TRACK, "C", "", None, 0).unwrap();
        let other = s.add_track(Some(jazz), RICK, "Jazz", "", None, 0).unwrap();

        s.reorder_tracks(None, &[c, a, b]).unwrap();
        assert_eq!(titles(&s, None), vec!["C", "A", "B"]);

        // Sons oubliés : à la suite, dans leur ordre. Doublons et autres listes : ignorés.
        s.reorder_tracks(None, &[b, b, other]).unwrap();
        assert_eq!(titles(&s, None), vec!["B", "C", "A"]);
        assert_eq!(titles(&s, Some(jazz)), vec!["Jazz"]);

        // Un nouveau son arrive toujours à la fin.
        s.add_track(None, "youtube:jNQXAC9IVRx", "D", "", None, 0).unwrap();
        assert_eq!(titles(&s, None), vec!["B", "C", "A", "D"]);

        assert!(matches!(
            s.reorder_tracks(Some(999), &[a]),
            Err(Error::PlaylistNotFound(999))
        ));
    }

    #[test]
    fn the_duration_is_shared_by_every_copy_of_a_sound() {
        let mut s = store();
        let jazz = s.create_playlist("Jazz", 0).unwrap();
        let a = s.add_track(None, RICK, "A", "", None, 0).unwrap();
        s.add_track(Some(jazz), RICK, "A", "", None, 0).unwrap();
        s.set_track_duration(a, 213_000).unwrap();
        assert!(s.music().unwrap().tracks.iter().all(|t| t.duration_ms == Some(213_000)));
        assert!(matches!(s.set_track_duration(999, 1), Err(Error::TrackNotFound(999))));
    }
}
