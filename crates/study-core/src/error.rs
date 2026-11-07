#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("erreur de base de données : {0}")]
    Db(#[from] rusqlite::Error),

    #[error("tâche introuvable (id {0})")]
    TaskNotFound(i64),

    #[error("cette tâche est déjà terminée (id {0})")]
    TaskDone(i64),

    #[error("le titre de la tâche est vide")]
    EmptyTitle,

    #[error("projet introuvable (id {0})")]
    ProjectNotFound(i64),

    #[error("le nom du projet est vide")]
    EmptyProjectName,

    #[error("lien de musique invalide ({0})")]
    InvalidTrackUri(String),

    #[error("ce son est déjà dans cette liste")]
    TrackExists,

    #[error("son introuvable (id {0})")]
    TrackNotFound(i64),

    #[error("playlist introuvable (id {0})")]
    PlaylistNotFound(i64),

    #[error("le nom de la playlist est vide")]
    EmptyPlaylistName,

    #[error("jour invalide : {0} (format attendu : AAAA-MM-JJ)")]
    InvalidDay(String),
}

pub type Result<T> = std::result::Result<T, Error>;
