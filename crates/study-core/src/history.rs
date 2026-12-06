//! Historique : les « commits » quotidiens et ce qu'affiche la heatmap.
//!
//! Chaque jour terminé est figé (« commité ») une fois minuit passé : son
//! total et le temps de chaque tâche, avec le nom de la tâche à ce moment-là.
//! Le jour en cours n'est jamais figé : il est recalculé en direct.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Local, NaiveDate, TimeZone};
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{Error, Result};
use crate::model::{DayDetail, DayTask, DayTotal, RangeDetail};
use crate::store::Store;
use crate::time::{Millis, date_bounds_in, date_in, day_key, parse_day_key};

/// Temps d'un jour, calculé à partir des segments.
struct DayComputation {
    /// Tout le temps du jour, tâche ou pas.
    total_ms: Millis,
    /// (id, nom, temps) des tâches, de la plus longue à la plus courte.
    tasks: Vec<(i64, String, Millis)>,
}

impl Store {
    /// Fige tous les jours terminés qui ne l'ont pas encore été.
    /// Renvoie le nombre de jours figés. Sans effet si tout est à jour.
    pub fn commit_pending_days(&mut self, now: Millis) -> Result<usize> {
        self.commit_pending_days_in(now, &Local)
    }

    /// Totaux des jours entre `from` et `to` inclus ("2026-08-07", "2026-11-06").
    /// Aujourd'hui est calculé en direct. Les jours sans étude sont omis.
    /// Appeler [`Store::commit_pending_days`] avant.
    pub fn history(&self, now: Millis, from: &str, to: &str) -> Result<Vec<DayTotal>> {
        self.history_in(now, from, to, &Local)
    }

    /// Années qui contiennent de l'étude, de la plus récente à la plus ancienne.
    /// L'année en cours est toujours présente.
    pub fn history_years(&self, now: Millis) -> Result<Vec<i32>> {
        self.history_years_in(now, &Local)
    }

    /// Résumé d'un jour ("2026-11-06").
    pub fn day_detail(&self, day: &str, now: Millis) -> Result<DayDetail> {
        self.day_detail_in(day, now, &Local)
    }

    /// Résumé des jours entre `from` et `to` inclus (un mois…) : total, et temps
    /// de chaque tâche sur toute la plage. Aujourd'hui est calculé en direct.
    /// Appeler [`Store::commit_pending_days`] avant.
    pub fn range_detail(&self, from: &str, to: &str, now: Millis) -> Result<RangeDetail> {
        self.range_detail_in(from, to, now, &Local)
    }

    pub fn commit_pending_days_in<Tz: TimeZone>(&mut self, now: Millis, tz: &Tz) -> Result<usize> {
        let today = date_in(now, tz);
        let tx = self.conn.transaction()?;

        // Premier jour à figer : le lendemain du dernier commit,
        // ou le jour du tout premier segment s'il n'y a encore aucun commit.
        let last: Option<String> =
            tx.query_row("SELECT MAX(day) FROM day_commits", [], |row| row.get(0))?;
        let first = match last {
            Some(key) => parse_day_key(&key)
                .ok_or_else(|| Error::InvalidDay(key.clone()))?
                .succ_opt(),
            None => {
                let first_start: Option<Millis> =
                    tx.query_row("SELECT MIN(started_at) FROM segments", [], |row| row.get(0))?;
                first_start.map(|at| date_in(at, tz))
            }
        };
        let Some(mut date) = first else {
            return Ok(0);
        };

        let mut committed = 0;
        while date < today {
            let key = day_key(date);
            let day = compute_day(&tx, date_bounds_in(date, tz), now)?;
            tx.execute(
                "INSERT INTO day_commits (day, total_ms, committed_at) VALUES (?1, ?2, ?3)",
                params![key, day.total_ms, now],
            )?;
            for (task_id, title, ms) in &day.tasks {
                tx.execute(
                    "INSERT INTO day_task_totals (day, task_id, title, ms) VALUES (?1, ?2, ?3, ?4)",
                    params![key, task_id, title, ms],
                )?;
            }
            committed += 1;
            let Some(next) = date.succ_opt() else { break };
            date = next;
        }

        tx.commit()?;
        Ok(committed)
    }

    pub fn history_in<Tz: TimeZone>(
        &self,
        now: Millis,
        from: &str,
        to: &str,
        tz: &Tz,
    ) -> Result<Vec<DayTotal>> {
        let from = parse_day(from)?;
        let to = parse_day(to)?;
        let today = date_in(now, tz);

        // Jours figés de la période (aujourd'hui n'est jamais figé)
        let mut stmt = self.conn.prepare(
            "SELECT day, total_ms FROM day_commits
             WHERE day >= ?1 AND day <= ?2 AND day < ?3 AND total_ms > 0
             ORDER BY day",
        )?;
        let mut totals = stmt
            .query_map(params![day_key(from), day_key(to), day_key(today)], |row| {
                Ok(DayTotal {
                    day: row.get(0)?,
                    total_ms: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        // Aujourd'hui, en direct, s'il fait partie de la période
        if from <= today && today <= to {
            let live = compute_day(&self.conn, date_bounds_in(today, tz), now)?;
            if live.total_ms > 0 {
                totals.push(DayTotal {
                    day: day_key(today),
                    total_ms: live.total_ms,
                });
            }
        }
        Ok(totals)
    }

    pub fn history_years_in<Tz: TimeZone>(&self, now: Millis, tz: &Tz) -> Result<Vec<i32>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT CAST(substr(day, 1, 4) AS INTEGER) FROM day_commits WHERE total_ms > 0",
        )?;
        let mut years = stmt
            .query_map([], |row| row.get::<_, i32>(0))?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?;
        years.insert(date_in(now, tz).year());
        Ok(years.into_iter().rev().collect())
    }

    pub fn day_detail_in<Tz: TimeZone>(&self, key: &str, now: Millis, tz: &Tz) -> Result<DayDetail> {
        let date = parse_day(key)?;
        let key = day_key(date);

        let committed: Option<Millis> = self
            .conn
            .query_row(
                "SELECT total_ms FROM day_commits WHERE day = ?1",
                [&key],
                |row| row.get(0),
            )
            .optional()?;

        let (total_ms, tasks) = match committed {
            // Jour figé : on relit le commit, avec les noms d'alors.
            Some(total_ms) => {
                let mut stmt = self.conn.prepare(
                    "SELECT title, ms FROM day_task_totals WHERE day = ?1 ORDER BY ms DESC, title",
                )?;
                let tasks = stmt
                    .query_map([&key], |row| {
                        Ok(DayTask {
                            title: row.get(0)?,
                            ms: row.get(1)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                (total_ms, tasks)
            }
            // Aujourd'hui (ou jour pas encore figé) : calcul en direct.
            None => {
                let day = compute_day(&self.conn, date_bounds_in(date, tz), now)?;
                let tasks = day
                    .tasks
                    .into_iter()
                    .map(|(_, title, ms)| DayTask { title, ms })
                    .collect();
                (day.total_ms, tasks)
            }
        };

        Ok(DayDetail {
            day: key,
            total_ms,
            tasks,
        })
    }

    pub fn range_detail_in<Tz: TimeZone>(
        &self,
        from: &str,
        to: &str,
        now: Millis,
        tz: &Tz,
    ) -> Result<RangeDetail> {
        let from = parse_day(from)?;
        let to = parse_day(to)?;
        let today = date_in(now, tz);
        let keys = (day_key(from), day_key(to), day_key(today));

        // Jours figés de la plage (aujourd'hui n'est jamais figé)
        let mut total_ms: Millis = self.conn.query_row(
            "SELECT COALESCE(SUM(total_ms), 0) FROM day_commits
             WHERE day >= ?1 AND day <= ?2 AND day < ?3",
            params![keys.0, keys.1, keys.2],
            |row| row.get(0),
        )?;

        // Tâche → (nom le plus récent, temps). Les jours sont lus dans l'ordre :
        // une tâche renommée en cours de mois garde son dernier nom.
        let mut by_task: HashMap<i64, (String, Millis)> = HashMap::new();
        let mut add = |id: i64, title: String, ms: Millis| {
            let entry = by_task.entry(id).or_insert_with(|| (String::new(), 0));
            entry.0 = title;
            entry.1 += ms;
        };

        let mut stmt = self.conn.prepare(
            "SELECT task_id, title, ms FROM day_task_totals
             WHERE day >= ?1 AND day <= ?2 AND day < ?3
             ORDER BY day",
        )?;
        let rows = stmt.query_map(params![keys.0, keys.1, keys.2], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Millis>(2)?,
            ))
        })?;
        for row in rows {
            let (id, title, ms) = row?;
            add(id, title, ms);
        }

        // Aujourd'hui, en direct, s'il fait partie de la plage
        if from <= today && today <= to {
            let live = compute_day(&self.conn, date_bounds_in(today, tz), now)?;
            total_ms += live.total_ms;
            for (id, title, ms) in live.tasks {
                add(id, title, ms);
            }
        }

        let mut tasks: Vec<DayTask> = by_task
            .into_values()
            .map(|(title, ms)| DayTask { title, ms })
            .collect();
        tasks.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.title.cmp(&b.title)));

        Ok(RangeDetail {
            from: keys.0,
            to: keys.1,
            total_ms,
            tasks,
        })
    }
}

fn parse_day(key: &str) -> Result<NaiveDate> {
    parse_day_key(key).ok_or_else(|| Error::InvalidDay(key.to_string()))
}

/// Temps passé entre `start` et `end` (exclue), découpé par tâche.
/// Les segments à cheval sur les bornes sont coupés ; un segment encore
/// ouvert compte jusqu'à `now`.
fn compute_day(conn: &Connection, (start, end): (Millis, Millis), now: Millis) -> Result<DayComputation> {
    let mut stmt = conn.prepare(
        "SELECT s.task_id, t.title,
                SUM(MAX(0, MIN(COALESCE(s.ended_at, ?3), ?2) - MAX(s.started_at, ?1)))
         FROM segments s
         LEFT JOIN tasks t ON t.id = s.task_id
         WHERE s.started_at < ?2 AND COALESCE(s.ended_at, ?3) > ?1
         GROUP BY s.task_id",
    )?;
    let rows = stmt.query_map(params![start, end, now], |row| {
        Ok((
            row.get::<_, Option<i64>>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Millis>(2)?,
        ))
    })?;

    let mut total_ms = 0;
    let mut tasks = Vec::new();
    for row in rows {
        let (task_id, title, ms) = row?;
        total_ms += ms;
        if let (Some(id), Some(title)) = (task_id, title) {
            if ms > 0 {
                tasks.push((id, title, ms));
            }
        }
    }
    tasks.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    Ok(DayComputation { total_ms, tasks })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    const MIN: Millis = 60_000;
    const HOUR: Millis = 60 * MIN;

    /// Instant du mois de novembre 2026, en UTC.
    fn at(day: u32, hour: u32, minute: u32) -> Millis {
        Utc.with_ymd_and_hms(2026, 11, day, hour, minute, 0)
            .unwrap()
            .timestamp_millis()
    }

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    fn task(title: &str, ms: Millis) -> DayTask {
        DayTask {
            title: title.into(),
            ms,
        }
    }

    #[test]
    fn commit_splits_time_at_midnight_and_keeps_old_titles() {
        let mut s = store();
        let a = s.add_task("Séries entières", at(1, 20, 0)).unwrap();
        s.start_task(a, at(1, 23, 30)).unwrap();
        s.pause_main(at(2, 0, 30)).unwrap();

        let committed = s.commit_pending_days_in(at(3, 9, 0), &Utc).unwrap();
        assert_eq!(committed, 2, "1er et 2 novembre");

        // Renommer après coup ne change pas l'historique figé
        s.rename_task(a, "Autre nom").unwrap();

        let d1 = s.day_detail_in("2026-11-01", at(3, 9, 0), &Utc).unwrap();
        assert_eq!(d1.total_ms, 30 * MIN);
        assert_eq!(d1.tasks, vec![task("Séries entières", 30 * MIN)]);

        let d2 = s.day_detail_in("2026-11-02", at(3, 9, 0), &Utc).unwrap();
        assert_eq!(d2.total_ms, 30 * MIN);
    }

    #[test]
    fn commit_runs_only_once_per_day() {
        let mut s = store();
        s.start_main(at(1, 10, 0)).unwrap();
        s.pause_main(at(1, 11, 0)).unwrap();

        assert_eq!(s.commit_pending_days_in(at(3, 9, 0), &Utc).unwrap(), 2);
        assert_eq!(s.commit_pending_days_in(at(3, 18, 0), &Utc).unwrap(), 0);
        assert_eq!(s.commit_pending_days_in(at(4, 9, 0), &Utc).unwrap(), 1, "le 3 novembre");

        let rows: i64 = s
            .conn
            .query_row("SELECT COUNT(*) FROM day_commits", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 3);
    }

    #[test]
    fn a_session_running_at_midnight_is_committed_up_to_midnight() {
        let mut s = store();
        s.start_main(at(1, 23, 0)).unwrap();
        // Le chrono tourne toujours à 0 h 10 quand le commit passe
        s.commit_pending_days_in(at(2, 0, 10), &Utc).unwrap();

        let d1 = s.day_detail_in("2026-11-01", at(2, 0, 10), &Utc).unwrap();
        assert_eq!(d1.total_ms, HOUR);
        let today = s.day_detail_in("2026-11-02", at(2, 0, 10), &Utc).unwrap();
        assert_eq!(today.total_ms, 10 * MIN);
    }

    #[test]
    fn history_lists_committed_days_and_today_live() {
        let mut s = store();
        s.start_main(at(1, 10, 0)).unwrap();
        s.pause_main(at(1, 12, 0)).unwrap();
        s.start_main(at(3, 9, 0)).unwrap(); // tourne encore

        let now = at(3, 9, 45);
        s.commit_pending_days_in(now, &Utc).unwrap();
        let history = s.history_in(now, "2026-08-04", "2026-11-03", &Utc).unwrap();
        assert_eq!(
            history,
            vec![
                DayTotal { day: "2026-11-01".into(), total_ms: 2 * HOUR },
                // le 2 novembre (vide) n'apparaît pas
                DayTotal { day: "2026-11-03".into(), total_ms: 45 * MIN },
            ]
        );
    }

    #[test]
    fn history_respects_the_period() {
        let mut s = store();
        s.start_main(at(1, 10, 0)).unwrap();
        s.pause_main(at(1, 11, 0)).unwrap();
        s.start_main(at(10, 8, 0)).unwrap(); // aujourd'hui, en cours
        let now = at(10, 9, 0);
        s.commit_pending_days_in(now, &Utc).unwrap();

        // Du 4 au 10 novembre : pas le 1er, mais aujourd'hui (le 10)
        let week = s.history_in(now, "2026-11-04", "2026-11-10", &Utc).unwrap();
        assert_eq!(week, vec![DayTotal { day: "2026-11-10".into(), total_ms: HOUR }]);
        // Une période passée ne contient pas aujourd'hui
        let past = s.history_in(now, "2026-11-01", "2026-11-09", &Utc).unwrap();
        assert_eq!(past, vec![DayTotal { day: "2026-11-01".into(), total_ms: HOUR }]);
        assert!(matches!(
            s.history_in(now, "hier", "2026-11-10", &Utc),
            Err(Error::InvalidDay(_))
        ));
    }

    #[test]
    fn years_with_study_are_listed_newest_first() {
        let mut s = store();
        assert_eq!(s.history_years_in(at(6, 12, 0), &Utc).unwrap(), vec![2026]);

        let dec_2025 = Utc.with_ymd_and_hms(2025, 12, 30, 10, 0, 0).unwrap().timestamp_millis();
        s.start_main(dec_2025).unwrap();
        s.pause_main(dec_2025 + HOUR).unwrap();
        s.commit_pending_days_in(at(6, 12, 0), &Utc).unwrap();
        assert_eq!(s.history_years_in(at(6, 12, 0), &Utc).unwrap(), vec![2026, 2025]);
    }

    #[test]
    fn time_without_task_counts_in_the_total_but_not_in_the_list() {
        let mut s = store();
        let a = s.add_task("Anki", at(1, 9, 0)).unwrap();
        s.start_main(at(1, 10, 0)).unwrap(); // sans tâche
        s.start_task(a, at(1, 10, 30)).unwrap();
        s.stop_task(at(1, 11, 0)).unwrap(); // le chrono continue, sans tâche
        s.pause_main(at(1, 11, 15)).unwrap();

        let detail = s.day_detail_in("2026-11-01", at(1, 12, 0), &Utc).unwrap();
        assert_eq!(detail.total_ms, 75 * MIN);
        assert_eq!(detail.tasks, vec![task("Anki", 30 * MIN)]);
    }

    #[test]
    fn a_deleted_task_keeps_its_name_in_the_history() {
        let mut s = store();
        let a = s.add_task("Fiche thermo", at(1, 9, 0)).unwrap();
        s.start_task(a, at(1, 10, 0)).unwrap();
        s.pause_main(at(1, 10, 40)).unwrap();
        s.delete_task(a, at(1, 11, 0)).unwrap();

        let detail = s.day_detail_in("2026-11-01", at(1, 12, 0), &Utc).unwrap();
        assert_eq!(detail.tasks, vec![task("Fiche thermo", 40 * MIN)]);
        // …mais elle n'est plus dans la liste des tâches
        assert!(s.snapshot(at(1, 12, 0)).unwrap().tasks.is_empty());
    }

    #[test]
    fn tasks_are_sorted_from_longest_to_shortest() {
        let mut s = store();
        let a = s.add_task("Courte", at(1, 9, 0)).unwrap();
        let b = s.add_task("Longue", at(1, 9, 0)).unwrap();
        s.start_task(a, at(1, 10, 0)).unwrap();
        s.start_task(b, at(1, 10, 20)).unwrap();
        s.pause_main(at(1, 12, 0)).unwrap();
        s.commit_pending_days_in(at(2, 9, 0), &Utc).unwrap();

        let detail = s.day_detail_in("2026-11-01", at(2, 9, 0), &Utc).unwrap();
        assert_eq!(
            detail.tasks,
            vec![task("Longue", 100 * MIN), task("Courte", 20 * MIN)]
        );
    }

    #[test]
    fn a_range_adds_up_each_task_over_its_days() {
        let mut s = store();
        let a = s.add_task("Analyse", at(1, 9, 0)).unwrap();
        let b = s.add_task("Anki", at(1, 9, 0)).unwrap();
        s.start_main(at(1, 9, 30)).unwrap(); // 30 min sans tâche
        s.start_task(a, at(1, 10, 0)).unwrap();
        s.pause_main(at(1, 11, 0)).unwrap();
        s.commit_pending_days_in(at(2, 8, 0), &Utc).unwrap();
        // Renommée le 2 : la plage garde le nom le plus récent
        s.rename_task(a, "Analyse 2").unwrap();
        s.start_task(a, at(2, 9, 0)).unwrap();
        s.start_task(b, at(2, 9, 30)).unwrap();
        s.pause_main(at(2, 9, 40)).unwrap();
        s.start_task(b, at(3, 9, 0)).unwrap(); // aujourd'hui, tourne encore

        let now = at(3, 10, 0);
        s.commit_pending_days_in(now, &Utc).unwrap();
        let range = s.range_detail_in("2026-11-01", "2026-11-30", now, &Utc).unwrap();
        assert_eq!(range.from, "2026-11-01");
        assert_eq!(range.to, "2026-11-30");
        assert_eq!(range.total_ms, 90 * MIN + 40 * MIN + HOUR);
        assert_eq!(
            range.tasks,
            vec![task("Analyse 2", 90 * MIN), task("Anki", 70 * MIN)]
        );

        // Sans aujourd'hui ni le 1er
        let past = s.range_detail_in("2026-11-02", "2026-11-02", now, &Utc).unwrap();
        assert_eq!(past.total_ms, 40 * MIN);
        assert_eq!(past.tasks, vec![task("Analyse 2", 30 * MIN), task("Anki", 10 * MIN)]);
    }

    #[test]
    fn an_invalid_day_is_rejected() {
        let s = store();
        assert!(matches!(
            s.day_detail_in("6 novembre", at(1, 0, 0), &Utc),
            Err(Error::InvalidDay(_))
        ));
    }
}
