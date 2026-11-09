//! Recherche YouTube : trouve des vidéos à partir d'un titre, sans clé d'API.
//!
//! On interroge l'API interne du site YouTube (celle de sa barre de recherche).
//! L'appel part de Rust : la page de l'app n'a pas le droit de l'appeler elle-même (CORS).
//! Si un jour YouTube change la forme de ses réponses, c'est ici qu'il faudra adapter.

use std::sync::LazyLock;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use study_core::Millis;

const SEARCH_URL: &str = "https://www.youtube.com/youtubei/v1/search?prettyPrint=false";
/// Version du site annoncée à YouTube (il accepte aussi les versions un peu anciennes).
const CLIENT_VERSION: &str = "2.20251101.00.00";
/// Filtre « Vidéos » : ni chaînes, ni playlists.
const VIDEOS_ONLY: &str = "EgIQAQ%3D%3D";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RESULTS: usize = 12;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .unwrap_or_default()
});

/// Une vidéo trouvée.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub video_id: String,
    pub title: String,
    /// Nom de la chaîne.
    pub author: String,
    /// None pour un direct.
    pub duration_ms: Option<Millis>,
    pub live: bool,
}

/// Cherche des vidéos YouTube, dans l'ordre de pertinence de YouTube.
#[tauri::command]
pub async fn search_youtube(query: String) -> Result<Vec<SearchResult>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let client = json!({ "clientName": "WEB", "clientVersion": CLIENT_VERSION, "hl": "fr" });
    let body = json!({
        "context": { "client": client },
        "query": query,
        "params": VIDEOS_ONLY,
    });
    let response = CLIENT
        .post(SEARCH_URL)
        .json(&body)
        .send()
        .await
        .map_err(|_| {
            "Impossible de joindre YouTube : vérifie ta connexion internet.".to_string()
        })?;
    if !response.status().is_success() {
        return Err(format!(
            "YouTube a refusé la recherche (erreur {}).",
            response.status().as_u16()
        ));
    }
    let data: Value = response
        .json()
        .await
        .map_err(|_| "Réponse de YouTube illisible.".to_string())?;
    Ok(parse_results(&data))
}

/// Les vidéos d'une réponse de recherche, où qu'elles soient rangées.
fn parse_results(data: &Value) -> Vec<SearchResult> {
    let mut found = Vec::new();
    collect(data, &mut found);
    found
}

fn collect(value: &Value, found: &mut Vec<SearchResult>) {
    if found.len() >= MAX_RESULTS {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key != "videoRenderer" {
                    collect(child, found);
                } else if let Some(video) = video(child)
                    && found.len() < MAX_RESULTS
                    && !found.iter().any(|f| f.video_id == video.video_id)
                {
                    found.push(video);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        _ => {}
    }
}

/// Une vidéo, sauf si elle n'est pas encore lisible (première ou direct programmés).
fn video(renderer: &Value) -> Option<SearchResult> {
    let video_id = renderer["videoId"].as_str()?;
    let valid_id = video_id.len() == 11
        && video_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid_id || !renderer["upcomingEventData"].is_null() {
        return None;
    }
    let title = text(&renderer["title"])?;
    let author = text(&renderer["ownerText"])
        .or_else(|| text(&renderer["longBylineText"]))
        .unwrap_or_default();
    let duration_ms = text(&renderer["lengthText"]).and_then(|length| parse_duration(&length));
    Some(SearchResult {
        video_id: video_id.to_string(),
        title,
        author,
        duration_ms,
        live: duration_ms.is_none() && is_live(renderer),
    })
}

/// Badge « En direct », ou mention « LIVE » sur la miniature.
fn is_live(renderer: &Value) -> bool {
    let badge = renderer["badges"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|badge| {
            badge["metadataBadgeRenderer"]["style"].as_str() == Some("BADGE_STYLE_TYPE_LIVE_NOW")
        });
    let overlay = renderer["thumbnailOverlays"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|overlay| {
            overlay["thumbnailOverlayTimeStatusRenderer"]["style"].as_str() == Some("LIVE")
        });
    badge || overlay
}

/// Texte YouTube : `{ "simpleText": "…" }` ou `{ "runs": [{ "text": "…" }, …] }`.
fn text(value: &Value) -> Option<String> {
    let text = match value["simpleText"].as_str() {
        Some(simple) => simple.to_string(),
        None => value["runs"]
            .as_array()?
            .iter()
            .filter_map(|run| run["text"].as_str())
            .collect(),
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// "5:22" → 322 000 ms ; "1:02:03" → 3 723 000 ms.
fn parse_duration(text: &str) -> Option<Millis> {
    let mut seconds: Millis = 0;
    for part in text.trim().split(':') {
        seconds = seconds * 60 + part.parse::<Millis>().ok()?;
    }
    Some(seconds * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer(id: &str, title: &str, length: Option<&str>) -> Value {
        let mut video = json!({
            "videoId": id,
            "title": { "runs": [{ "text": title }] },
            "ownerText": { "runs": [{ "text": "Daft Punk" }] },
        });
        if let Some(length) = length {
            video["lengthText"] = json!({ "simpleText": length });
        }
        json!({ "videoRenderer": video })
    }

    /// Réponse de recherche simplifiée, rangée comme celle de YouTube.
    fn response(items: Vec<Value>) -> Value {
        json!({
            "contents": { "twoColumnSearchResultsRenderer": { "primaryContents": {
                "sectionListRenderer": { "contents": [{ "itemSectionRenderer": { "contents": items } }] }
            } } }
        })
    }

    #[test]
    fn reads_videos_in_order() {
        let data = response(vec![
            renderer(
                "FGBhQbmPwH8",
                "One More Time (Official Video)",
                Some("5:22"),
            ),
            json!({ "adSlotRenderer": {} }),
            renderer(
                "A2VpR8HahKc",
                "One More Time (Official Audio)",
                Some("1:02:03"),
            ),
        ]);
        let results = parse_results(&data);
        assert_eq!(
            results,
            vec![
                SearchResult {
                    video_id: "FGBhQbmPwH8".into(),
                    title: "One More Time (Official Video)".into(),
                    author: "Daft Punk".into(),
                    duration_ms: Some(322_000),
                    live: false,
                },
                SearchResult {
                    video_id: "A2VpR8HahKc".into(),
                    title: "One More Time (Official Audio)".into(),
                    author: "Daft Punk".into(),
                    duration_ms: Some(3_723_000),
                    live: false,
                },
            ]
        );
    }

    #[test]
    fn joins_title_runs_and_falls_back_to_byline() {
        let data = json!({ "videoRenderer": {
            "videoId": "jNQXAC9IVRw",
            "title": { "runs": [{ "text": "Me at " }, { "text": "the zoo" }] },
            "longBylineText": { "runs": [{ "text": "jawed" }] },
            "lengthText": { "simpleText": "0:19" },
        } });
        let results = parse_results(&data);
        assert_eq!(results[0].title, "Me at the zoo");
        assert_eq!(results[0].author, "jawed");
    }

    #[test]
    fn detects_live_streams() {
        let mut live = renderer("jfKfPfyJRdk", "lofi hip hop radio", None);
        live["videoRenderer"]["badges"] =
            json!([{ "metadataBadgeRenderer": { "style": "BADGE_STYLE_TYPE_LIVE_NOW" } }]);
        let results = parse_results(&response(vec![live]));
        assert!(results[0].live);
        assert_eq!(results[0].duration_ms, None);
    }

    #[test]
    fn skips_upcoming_duplicates_and_bad_ids() {
        let mut upcoming = renderer("aaaaaaaaaaa", "Première", None);
        upcoming["videoRenderer"]["upcomingEventData"] = json!({ "startTime": "1800000000" });
        let data = response(vec![
            upcoming,
            renderer("FGBhQbmPwH8", "One More Time", Some("5:22")),
            renderer("FGBhQbmPwH8", "One More Time", Some("5:22")),
            renderer("not-an-id", "Cassé", Some("1:00")),
        ]);
        let ids: Vec<_> = parse_results(&data)
            .into_iter()
            .map(|r| r.video_id)
            .collect();
        assert_eq!(ids, vec!["FGBhQbmPwH8"]);
    }

    #[test]
    fn keeps_at_most_max_results() {
        let items = (0..20)
            .map(|i| renderer(&format!("video{i:06}"), "Titre", Some("3:00")))
            .collect();
        assert_eq!(parse_results(&response(items)).len(), MAX_RESULTS);
    }

    /// Interroge le vrai YouTube : `cargo test -- --ignored search_on_youtube`.
    /// À lancer si la recherche ne trouve plus rien (YouTube a changé ses réponses ?).
    #[test]
    #[ignore = "a besoin d'internet"]
    fn search_on_youtube() {
        let results =
            tauri::async_runtime::block_on(search_youtube("daft punk one more time".into()))
                .unwrap();
        assert!(results.len() >= 5, "{results:#?}");
        assert!(
            results
                .iter()
                .all(|r| !r.title.is_empty() && !r.author.is_empty())
        );
        assert!(results.iter().any(|r| r.duration_ms.is_some()));
    }

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("0:19"), Some(19_000));
        assert_eq!(parse_duration("12:00"), Some(720_000));
        assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration("EN DIRECT"), None);
    }
}
