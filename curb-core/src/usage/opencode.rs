use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::{
    Event, EventKind, Layout, Provider, ProviderRoot, ReaderState, SourceReport, UsageError,
    dedupe, event_is_since, sort_events, user_input_event,
};

pub(super) fn provider() -> Provider {
    Provider {
        id: "opencode",
        roots,
        read_file: read_database,
        tail_file: |_| Ok(Vec::new()),
    }
}

fn roots(home: &Path) -> Vec<ProviderRoot> {
    vec![ProviderRoot {
        path: home
            .join(".local")
            .join("share")
            .join("opencode")
            .join("opencode.db"),
        layout: Layout::File,
        tailable: false,
    }]
}

pub(super) fn database_since(
    path: &Path,
    since: Option<DateTime<Utc>>,
) -> Result<(Vec<Event>, SourceReport), UsageError> {
    let mut events = parse_database(path)?;
    events.retain(|event| event_is_since(event, since));
    sort_events(&mut events);
    let report = SourceReport {
        provider: "opencode".to_string(),
        files: usize::from(path.exists()),
        events: events.len(),
        error: None,
    };
    Ok((events, report))
}

fn read_database(
    _state: &mut ReaderState,
    _state_dir: Option<&Path>,
    path: &Path,
) -> Result<Vec<Event>, UsageError> {
    Ok(database_since(path, None)?.0)
}

fn parse_database(path: &Path) -> Result<Vec<Event>, UsageError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|source| sqlite_error(path, source))?;
    connection
        .busy_timeout(Duration::from_millis(100))
        .map_err(|source| sqlite_error(path, source))?;
    let mut statement = connection
        .prepare(
            r#"
            SELECT
                message.id,
                message.session_id,
                session.directory,
                message.time_created,
                json_extract(message.data, '$.role'),
                COALESCE(
                    NULLIF(json_extract(message.data, '$.model'), ''),
                    NULLIF(json_extract(message.data, '$.modelID'), '')
                ),
                json_extract(message.data, '$.providerID'),
                json_extract(message.data, '$.tokens.input'),
                json_extract(message.data, '$.tokens.output'),
                json_extract(message.data, '$.tokens.reasoning'),
                json_extract(message.data, '$.tokens.cache.read'),
                json_extract(message.data, '$.tokens.cache.write'),
                json_extract(message.data, '$.tokens.total')
            FROM message
            JOIN session ON session.id = message.session_id
            WHERE json_extract(message.data, '$.role') = 'user'
               OR json_type(message.data, '$.tokens') = 'object'
            ORDER BY message.session_id, message.time_created, message.id
            "#,
        )
        .map_err(|source| sqlite_error(path, source))?;
    let mut rows = statement
        .query([])
        .map_err(|source| sqlite_error(path, source))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|source| sqlite_error(path, source))? {
        let message_id: String = row.get(0).map_err(|source| sqlite_error(path, source))?;
        let session_id: String = row.get(1).map_err(|source| sqlite_error(path, source))?;
        let directory: String = row.get(2).map_err(|source| sqlite_error(path, source))?;
        let time_created = read_i64(row, 3).map_err(|source| sqlite_error(path, source))?;
        let role: Option<String> = row.get(4).map_err(|source| sqlite_error(path, source))?;
        let model: Option<String> = row.get(5).map_err(|source| sqlite_error(path, source))?;
        let provider_id: Option<String> =
            row.get(6).map_err(|source| sqlite_error(path, source))?;
        let timestamp = DateTime::<Utc>::from_timestamp_millis(time_created);
        let cwd = non_empty_path(directory);
        if role.as_deref() == Some("user") {
            out.push(user_input_event(
                "opencode",
                "opencode.sqlite",
                path,
                Some(session_id),
                cwd,
                timestamp,
            ));
            continue;
        }
        let input_tokens = read_i64(row, 7).map_err(|source| sqlite_error(path, source))?;
        let output_tokens = read_i64(row, 8).map_err(|source| sqlite_error(path, source))?;
        let reasoning_output_tokens =
            read_i64(row, 9).map_err(|source| sqlite_error(path, source))?;
        let cached_input_tokens = read_i64(row, 10).map_err(|source| sqlite_error(path, source))?;
        let cache_creation_input_tokens =
            read_i64(row, 11).map_err(|source| sqlite_error(path, source))?;
        let provider_total = read_i64(row, 12).map_err(|source| sqlite_error(path, source))?;
        let computed_total = input_tokens
            + cached_input_tokens
            + cache_creation_input_tokens
            + output_tokens
            + reasoning_output_tokens;
        let total_tokens = provider_total.max(computed_total);
        if total_tokens == 0 {
            continue;
        }
        out.push(Event {
            kind: EventKind::TokenCheckpoint,
            provider: "opencode".to_string(),
            source: "opencode.sqlite".to_string(),
            source_path: path.to_path_buf(),
            session_id: Some(session_id),
            turn_id: Some(message_id.clone()),
            request_id: Some(message_id),
            model: model.or(provider_id),
            cwd,
            timestamp,
            input_tokens,
            cached_input_tokens,
            cache_creation_input_tokens,
            output_tokens,
            reasoning_output_tokens,
            total_tokens,
            spent_tokens: input_tokens
                + cache_creation_input_tokens
                + output_tokens
                + reasoning_output_tokens,
            cumulative_tokens: 0,
            model_context_window: 0,
        });
    }
    Ok(dedupe(out))
}

fn read_i64(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<i64> {
    match row.get_ref(index)? {
        ValueRef::Null => Ok(0),
        ValueRef::Integer(value) => Ok(value),
        ValueRef::Real(value) => Ok(value.round() as i64),
        ValueRef::Text(value) => Ok(std::str::from_utf8(value)
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0)),
        ValueRef::Blob(_) => Ok(0),
    }
}

fn non_empty_path(value: String) -> Option<PathBuf> {
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn sqlite_error(path: &Path, source: rusqlite::Error) -> UsageError {
    UsageError::Sqlite {
        path: path.to_path_buf(),
        source,
    }
}
