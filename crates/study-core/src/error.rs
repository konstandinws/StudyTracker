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
}

pub type Result<T> = std::result::Result<T, Error>;
