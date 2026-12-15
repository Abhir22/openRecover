use openrecover_core::{MediaType, OpenRecoverError, RecoveredFile, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaseRecord {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_utc: String,
    pub updated_utc: String,
}

pub struct CaseDatabase {
    connection: Connection,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PersistedScan {
    pub case_id: i64,
    pub acquisition_id: i64,
    pub storage_image_id: i64,
    pub scan_session_id: i64,
    pub candidate_count: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PersistedAcquisition {
    pub case_id: i64,
    pub device_row_id: i64,
    pub acquisition_id: i64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaseSnapshot {
    pub case: CaseRecord,
    pub devices: Vec<DeviceRecord>,
    pub acquisitions: Vec<AcquisitionRecord>,
    #[serde(default)]
    pub acquired_files: Vec<AcquiredFileRecord>,
    pub images: Vec<StorageImageRecord>,
    pub scans: Vec<ScanRecord>,
    pub recovered_files: Vec<RecoveredFileRecord>,
    pub activity: Vec<ActivityRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AcquiredFileRecord {
    pub id: i64,
    pub acquisition_id: i64,
    pub source_path: String,
    pub local_path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub acquired_utc: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceRecord {
    pub id: i64,
    pub device_id: String,
    pub profile_json: String,
    pub created_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AcquisitionRecord {
    pub id: i64,
    pub method: String,
    pub started_utc: String,
    pub completed_utc: Option<String>,
    pub status: String,
    pub provenance_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StorageImageRecord {
    pub id: i64,
    pub path: String,
    pub size_bytes: i64,
    pub sha256: Option<String>,
    pub read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScanRecord {
    pub id: i64,
    pub storage_image_id: i64,
    pub media_type: String,
    pub started_utc: String,
    pub completed_utc: Option<String>,
    pub status: String,
    pub candidate_count: i64,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecoveredFileRecord {
    pub id: i64,
    pub scan_session_id: i64,
    pub source_offset: i64,
    pub media_type: String,
    pub path: String,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub original_path: Option<String>,
    pub recovered_size: i64,
    pub status: String,
    pub confidence: String,
    pub sha256: String,
    pub provenance: String,
    pub structurally_valid: bool,
    pub complete: bool,
    pub decoder_valid: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityRecord {
    pub event_utc: String,
    pub action: String,
    pub details_json: String,
}

fn map_sql(error: rusqlite::Error) -> OpenRecoverError {
    OpenRecoverError::InvalidInput(format!("SQLite error: {error}"))
}
fn now_utc() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{seconds}")
}

fn scan_warnings(parameters_json: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(parameters_json)
        .ok()
        .and_then(|parameters| {
            parameters
                .get("warnings")
                .and_then(|value| value.as_array())
                .cloned()
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect()
}

impl CaseDatabase {
    pub fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path).map_err(map_sql)?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
            .map_err(map_sql)?;
        let database = Self { connection };
        database.migrate()?;
        Ok(database)
    }
    pub fn open_in_memory() -> Result<Self> {
        let connection = Connection::open_in_memory().map_err(map_sql)?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON;")
            .map_err(map_sql)?;
        let database = Self { connection };
        database.migrate()?;
        Ok(database)
    }
    fn migrate(&self) -> Result<()> {
        self.connection.execute_batch(SCHEMA).map_err(map_sql)?;
        // Additive migrations keep existing cases readable on upgrade.
        for (table, column) in [
            ("recovered_files", "source_path"),
            ("recovered_files", "original_path"),
            ("acquisition_files", "category"),
        ] {
            let exists: bool = self
                .connection
                .query_row(
                    &format!(
                        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('{table}') WHERE name=?1)"
                    ),
                    [column],
                    |row| row.get(0),
                )
                .map_err(map_sql)?;
            if !exists {
                self.connection
                    .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} TEXT"))
                    .map_err(map_sql)?;
            }
        }
        Ok(())
    }
    pub fn create_case(&mut self, name: &str, description: Option<&str>) -> Result<CaseRecord> {
        if name.trim().is_empty() {
            return Err(OpenRecoverError::InvalidInput(
                "case name cannot be empty".into(),
            ));
        }
        let timestamp = now_utc();
        let tx = self.connection.transaction().map_err(map_sql)?;
        tx.execute(
            "INSERT INTO cases(name,description,created_utc,updated_utc) VALUES(?1,?2,?3,?3)",
            params![name.trim(), description, timestamp],
        )
        .map_err(map_sql)?;
        let id = tx.last_insert_rowid();
        tx.execute("INSERT INTO activity_logs(case_id,event_utc,action,details_json) VALUES(?1,?2,'case_created','{}')",params![id,timestamp]).map_err(map_sql)?;
        tx.commit().map_err(map_sql)?;
        self.show_case(id)?
            .ok_or_else(|| OpenRecoverError::InvalidInput("created case could not be read".into()))
    }
    pub fn list_cases(&self) -> Result<Vec<CaseRecord>> {
        let mut statement = self
            .connection
            .prepare("SELECT id,name,description,created_utc,updated_utc FROM cases ORDER BY id")
            .map_err(map_sql)?;
        let rows = statement
            .query_map([], |row| {
                Ok(CaseRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    created_utc: row.get(3)?,
                    updated_utc: row.get(4)?,
                })
            })
            .map_err(map_sql)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(map_sql)
    }
    pub fn show_case(&self, id: i64) -> Result<Option<CaseRecord>> {
        let mut statement = self
            .connection
            .prepare("SELECT id,name,description,created_utc,updated_utc FROM cases WHERE id=?1")
            .map_err(map_sql)?;
        let mut rows = statement.query(params![id]).map_err(map_sql)?;
        match rows.next().map_err(map_sql)? {
            Some(row) => Ok(Some(CaseRecord {
                id: row.get(0).map_err(map_sql)?,
                name: row.get(1).map_err(map_sql)?,
                description: row.get(2).map_err(map_sql)?,
                created_utc: row.get(3).map_err(map_sql)?,
                updated_utc: row.get(4).map_err(map_sql)?,
            })),
            None => Ok(None),
        }
    }
    pub fn resolve_case(&mut self, requested: Option<i64>) -> Result<CaseRecord> {
        if let Some(id) = requested {
            return self.show_case(id)?.ok_or_else(|| {
                OpenRecoverError::InvalidInput(format!("case {id} does not exist"))
            });
        }
        if let Some(existing) = self.list_cases()?.into_iter().next() {
            return Ok(existing);
        }
        self.create_case(
            "Default CLI case",
            Some("Automatically created for a scan without --case-id"),
        )
    }
    pub fn case_snapshot(&self, case_id: i64) -> Result<CaseSnapshot> {
        let case = self.show_case(case_id)?.ok_or_else(|| {
            OpenRecoverError::InvalidInput(format!("case {case_id} does not exist"))
        })?;
        let devices = query_rows(
            &self.connection,
            "SELECT id,device_id,profile_json,created_utc FROM devices WHERE case_id=?1 ORDER BY id DESC",
            case_id,
            |row| {
                Ok(DeviceRecord {
                    id: row.get(0)?,
                    device_id: row.get(1)?,
                    profile_json: row.get(2)?,
                    created_utc: row.get(3)?,
                })
            },
        )?;
        let acquisitions = query_rows(
            &self.connection,
            "SELECT id,method,started_utc,completed_utc,status,provenance_json FROM acquisitions WHERE case_id=?1 ORDER BY id DESC",
            case_id,
            |row| {
                Ok(AcquisitionRecord {
                    id: row.get(0)?,
                    method: row.get(1)?,
                    started_utc: row.get(2)?,
                    completed_utc: row.get(3)?,
                    status: row.get(4)?,
                    provenance_json: row.get(5)?,
                })
            },
        )?;
        let acquired_files = query_rows(
            &self.connection,
            "SELECT af.id,af.acquisition_id,af.source_path,af.local_path,af.size_bytes,af.sha256,af.acquired_utc,af.category FROM acquisition_files af JOIN acquisitions a ON a.id=af.acquisition_id WHERE a.case_id=?1 ORDER BY af.id DESC",
            case_id,
            |row| {
                let source_path: String = row.get(2)?;
                let category = row
                    .get::<_, Option<String>>(7)?
                    .unwrap_or_else(|| acquisition::classify_phone_path(&source_path).to_string());
                Ok(AcquiredFileRecord {
                    id: row.get(0)?,
                    acquisition_id: row.get(1)?,
                    source_path,
                    local_path: row.get(3)?,
                    size_bytes: row.get(4)?,
                    sha256: row.get(5)?,
                    acquired_utc: row.get(6)?,
                    category,
                })
            },
        )?;
        let images = query_rows(
            &self.connection,
            "SELECT id,path,size_bytes,sha256,read_only FROM storage_images WHERE case_id=?1 ORDER BY id DESC",
            case_id,
            |row| {
                Ok(StorageImageRecord {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    size_bytes: row.get(2)?,
                    sha256: row.get(3)?,
                    read_only: row.get::<_, i64>(4)? == 1,
                })
            },
        )?;
        let scans = query_rows(
            &self.connection,
            "SELECT s.id,s.storage_image_id,s.media_type,s.started_utc,s.completed_utc,s.status,COUNT(c.id),s.parameters_json FROM scan_sessions s LEFT JOIN recovery_candidates c ON c.scan_session_id=s.id WHERE s.case_id=?1 GROUP BY s.id ORDER BY s.id DESC",
            case_id,
            |row| {
                Ok(ScanRecord {
                    id: row.get(0)?,
                    storage_image_id: row.get(1)?,
                    media_type: row.get(2)?,
                    started_utc: row.get(3)?,
                    completed_utc: row.get(4)?,
                    status: row.get(5)?,
                    candidate_count: row.get(6)?,
                    warnings: scan_warnings(&row.get::<_, String>(7)?),
                })
            },
        )?;
        let recovered_files = query_rows(
            &self.connection,
            "SELECT f.id,c.scan_session_id,c.source_offset,c.media_type,f.path,f.recovered_size,f.status,f.confidence,f.sha256,c.provenance,v.structurally_valid,v.complete,v.decoder_valid,v.width,v.height,f.source_path,f.original_path FROM recovered_files f JOIN recovery_candidates c ON c.id=f.candidate_id JOIN scan_sessions s ON s.id=c.scan_session_id JOIN validation_results v ON v.recovered_file_id=f.id WHERE s.case_id=?1 ORDER BY f.id DESC",
            case_id,
            |row| {
                Ok(RecoveredFileRecord {
                    id: row.get(0)?,
                    scan_session_id: row.get(1)?,
                    source_offset: row.get(2)?,
                    media_type: row.get(3)?,
                    path: row.get(4)?,
                    source_path: row.get(15)?,
                    original_path: row.get(16)?,
                    recovered_size: row.get(5)?,
                    status: row.get(6)?,
                    confidence: row.get(7)?,
                    sha256: row.get(8)?,
                    provenance: row.get(9)?,
                    structurally_valid: row.get::<_, i64>(10)? == 1,
                    complete: row.get::<_, i64>(11)? == 1,
                    decoder_valid: row.get::<_, Option<i64>>(12)?.map(|value| value == 1),
                    width: row.get(13)?,
                    height: row.get(14)?,
                })
            },
        )?;
        let activity = query_rows(
            &self.connection,
            "SELECT event_utc,action,details_json FROM activity_logs WHERE case_id=?1 ORDER BY id DESC LIMIT 200",
            case_id,
            |row| {
                Ok(ActivityRecord {
                    event_utc: row.get(0)?,
                    action: row.get(1)?,
                    details_json: row.get(2)?,
                })
            },
        )?;
        Ok(CaseSnapshot {
            case,
            devices,
            acquisitions,
            acquired_files,
            images,
            scans,
            recovered_files,
            activity,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn persist_adb_acquisition(
        &mut self,
        case_id: i64,
        report: &acquisition::AcquisitionReport,
    ) -> Result<PersistedAcquisition> {
        if self.show_case(case_id)?.is_none() {
            return Err(OpenRecoverError::InvalidInput(format!(
                "case {case_id} does not exist"
            )));
        }
        let tx = self.connection.transaction().map_err(map_sql)?;
        let profile = serde_json::to_string(&report.device)
            .map_err(|e| OpenRecoverError::InvalidInput(e.to_string()))?;
        tx.execute(
            "INSERT INTO devices(case_id,device_id,profile_json,created_utc) VALUES(?1,?2,?3,?4)",
            params![
                case_id,
                report.device.device_id,
                profile,
                report.started_utc
            ],
        )
        .map_err(map_sql)?;
        let device_row_id = tx.last_insert_rowid();
        let provenance=serde_json::json!({"external_acquisition_id":report.acquisition_id,"destination":report.destination,"source_preserved":report.source_preserved,"failures":report.failed_operations,"skipped":report.skipped_operations,"notes":report.notes}).to_string();
        tx.execute("INSERT INTO acquisitions(case_id,device_id,method,started_utc,completed_utc,status,provenance_json) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![case_id,device_row_id,report.method,report.started_utc,report.completed_utc,if report.failed_operations.is_empty(){"completed"}else{"partial"},provenance]).map_err(map_sql)?;
        let acquisition_id = tx.last_insert_rowid();
        for file in &report.collected_files {
            let size = i64::try_from(file.size_bytes).map_err(|_| {
                OpenRecoverError::InvalidInput(
                    "acquired file size exceeds SQLite integer range".into(),
                )
            })?;
            tx.execute("INSERT INTO acquisition_files(acquisition_id,source_path,local_path,size_bytes,sha256,acquired_utc,source_timestamp,category) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![acquisition_id,file.source_path,file.local_path.to_string_lossy(),size,file.sha256,file.acquired_utc,file.source_timestamp,file.category]).map_err(map_sql)?;
            let file_id = tx.last_insert_rowid();
            tx.execute("INSERT INTO evidence_hashes(case_id,entity_type,entity_id,algorithm,digest,created_utc) VALUES(?1,'acquisition_file',?2,'sha256',?3,?4)",params![case_id,file_id,file.sha256,file.acquired_utc]).map_err(map_sql)?;
        }
        tx.execute("INSERT INTO activity_logs(case_id,event_utc,action,details_json) VALUES(?1,?2,'acquisition_completed',?3)",params![case_id,report.completed_utc,serde_json::json!({"acquisition_id":acquisition_id,"method":report.method,"file_count":report.collected_files.len(),"failure_count":report.failed_operations.len()}).to_string()]).map_err(map_sql)?;
        tx.execute(
            "UPDATE cases SET updated_utc=?2 WHERE id=?1",
            params![case_id, report.completed_utc],
        )
        .map_err(map_sql)?;
        tx.commit().map_err(map_sql)?;
        Ok(PersistedAcquisition {
            case_id,
            device_row_id,
            acquisition_id,
            file_count: report.collected_files.len(),
        })
    }
    #[allow(clippy::too_many_arguments)] // Explicit forensic transaction boundary.
    /// An empty `image_sha256` means the source content has not been hashed.
    /// Directory scans use this sentinel; path/identifier hashes are not evidence.
    /// String entries in `parameters_json.warnings` persist a partial scan status.
    pub fn persist_scan(
        &mut self,
        case_id: i64,
        image_path: &Path,
        image_size: u64,
        image_sha256: &str,
        media_type: MediaType,
        parameters_json: &str,
        results: &[RecoveredFile],
    ) -> Result<PersistedScan> {
        if self.show_case(case_id)?.is_none() {
            return Err(OpenRecoverError::InvalidInput(format!(
                "case {case_id} does not exist"
            )));
        }
        let timestamp = now_utc();
        let source_hash = (!image_sha256.is_empty()).then_some(image_sha256);
        let warnings = scan_warnings(parameters_json);
        let status = if warnings.is_empty() {
            "completed"
        } else {
            "partial"
        };
        let tx = self.connection.transaction().map_err(map_sql)?;
        tx.execute("INSERT INTO acquisitions(case_id,method,started_utc,completed_utc,status,provenance_json) VALUES(?1,'existing_raw_image',?2,?2,?3,?4)",params![case_id,timestamp,status,serde_json::json!({"source":image_path,"read_only":true,"warnings":warnings}).to_string()]).map_err(map_sql)?;
        let acquisition_id = tx.last_insert_rowid();
        let image_size = i64::try_from(image_size).map_err(|_| {
            OpenRecoverError::InvalidInput("image size exceeds SQLite integer range".into())
        })?;
        tx.execute("INSERT INTO storage_images(case_id,acquisition_id,path,size_bytes,sha256,read_only) VALUES(?1,?2,?3,?4,?5,1)",params![case_id,acquisition_id,image_path.to_string_lossy(),image_size,source_hash]).map_err(map_sql)?;
        let storage_image_id = tx.last_insert_rowid();
        tx.execute("INSERT INTO scan_sessions(case_id,storage_image_id,media_type,started_utc,completed_utc,status,parameters_json) VALUES(?1,?2,?3,?4,?4,?5,?6)",params![case_id,storage_image_id,format!("{:?}",media_type).to_ascii_lowercase(),timestamp,status,parameters_json]).map_err(map_sql)?;
        let scan_session_id = tx.last_insert_rowid();
        for result in results {
            let estimated_length = i64::try_from(result.length).map_err(|_| {
                OpenRecoverError::InvalidInput(
                    "recovered length exceeds SQLite integer range".into(),
                )
            })?;
            let source_offset = i64::try_from(result.source_offset).map_err(|_| {
                OpenRecoverError::InvalidInput("source offset exceeds SQLite integer range".into())
            })?;
            tx.execute("INSERT INTO recovery_candidates(scan_session_id,source_offset,estimated_length,media_type,status,provenance) VALUES(?1,?2,?3,?4,?5,?6)",params![scan_session_id,source_offset,estimated_length,format!("{:?}",result.media_type).to_ascii_lowercase(),format!("{:?}",result.status).to_ascii_lowercase(),result.provenance]).map_err(map_sql)?;
            let candidate_id = tx.last_insert_rowid();
            tx.execute("INSERT INTO recovered_files(candidate_id,path,recovered_size,status,confidence,sha256,source_path,original_path) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![candidate_id,result.path.to_string_lossy(),estimated_length,format!("{:?}",result.status).to_ascii_lowercase(),format!("{:?}",result.confidence).to_ascii_lowercase(),result.sha256,result.source_path,result.original_path]).map_err(map_sql)?;
            let recovered_file_id = tx.last_insert_rowid();
            tx.execute("INSERT INTO validation_results(recovered_file_id,structurally_valid,complete,decoder_valid,width,height,duration_seconds,messages_json) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![recovered_file_id,result.validation.structurally_valid as i32,result.validation.complete as i32,result.validation.decodable.map(i32::from),result.validation.width,result.validation.height,result.validation.duration_seconds,serde_json::to_string(&result.validation.messages).map_err(|e|OpenRecoverError::InvalidInput(e.to_string()))?]).map_err(map_sql)?;
            tx.execute("INSERT INTO evidence_hashes(case_id,entity_type,entity_id,algorithm,digest,created_utc) VALUES(?1,'recovered_file',?2,'sha256',?3,?4)",params![case_id,recovered_file_id,result.sha256,timestamp]).map_err(map_sql)?;
        }
        if let Some(source_hash) = source_hash {
            tx.execute("INSERT INTO evidence_hashes(case_id,entity_type,entity_id,algorithm,digest,created_utc) VALUES(?1,'storage_image',?2,'sha256',?3,?4)",params![case_id,storage_image_id,source_hash,timestamp]).map_err(map_sql)?;
        }
        tx.execute("INSERT INTO activity_logs(case_id,event_utc,action,details_json) VALUES(?1,?2,'scan_completed',?3)",params![case_id,timestamp,serde_json::json!({"scan_session_id":scan_session_id,"candidate_count":results.len(),"media_type":media_type,"status":status,"warnings":warnings}).to_string()]).map_err(map_sql)?;
        tx.execute(
            "UPDATE cases SET updated_utc=?2 WHERE id=?1",
            params![case_id, timestamp],
        )
        .map_err(map_sql)?;
        tx.commit().map_err(map_sql)?;
        Ok(PersistedScan {
            case_id,
            acquisition_id,
            storage_image_id,
            scan_session_id,
            candidate_count: results.len(),
        })
    }
}

fn query_rows<T, F>(connection: &Connection, sql: &str, case_id: i64, map: F) -> Result<Vec<T>>
where
    F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
{
    let mut statement = connection.prepare(sql).map_err(map_sql)?;
    let rows = statement
        .query_map(params![case_id], map)
        .map_err(map_sql)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(map_sql)
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS cases(id INTEGER PRIMARY KEY,name TEXT NOT NULL,description TEXT,created_utc TEXT NOT NULL,updated_utc TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS devices(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,device_id TEXT NOT NULL,profile_json TEXT NOT NULL,created_utc TEXT NOT NULL,FOREIGN KEY(case_id) REFERENCES cases(id));
CREATE TABLE IF NOT EXISTS acquisitions(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,device_id INTEGER,method TEXT NOT NULL,started_utc TEXT NOT NULL,completed_utc TEXT,status TEXT NOT NULL,provenance_json TEXT NOT NULL,FOREIGN KEY(case_id) REFERENCES cases(id),FOREIGN KEY(device_id) REFERENCES devices(id));
CREATE TABLE IF NOT EXISTS acquisition_files(id INTEGER PRIMARY KEY,acquisition_id INTEGER NOT NULL,source_path TEXT NOT NULL,local_path TEXT NOT NULL,size_bytes INTEGER NOT NULL,sha256 TEXT NOT NULL,acquired_utc TEXT NOT NULL,source_timestamp TEXT,FOREIGN KEY(acquisition_id) REFERENCES acquisitions(id));
CREATE TABLE IF NOT EXISTS storage_images(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,acquisition_id INTEGER,path TEXT NOT NULL,size_bytes INTEGER NOT NULL,sha256 TEXT,read_only INTEGER NOT NULL CHECK(read_only=1),FOREIGN KEY(case_id) REFERENCES cases(id),FOREIGN KEY(acquisition_id) REFERENCES acquisitions(id));
CREATE TABLE IF NOT EXISTS scan_sessions(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,storage_image_id INTEGER NOT NULL,media_type TEXT NOT NULL,started_utc TEXT NOT NULL,completed_utc TEXT,status TEXT NOT NULL,parameters_json TEXT NOT NULL,FOREIGN KEY(case_id) REFERENCES cases(id),FOREIGN KEY(storage_image_id) REFERENCES storage_images(id));
CREATE TABLE IF NOT EXISTS recovery_candidates(id INTEGER PRIMARY KEY,scan_session_id INTEGER NOT NULL,source_offset INTEGER NOT NULL,estimated_length INTEGER,media_type TEXT NOT NULL,status TEXT NOT NULL,provenance TEXT NOT NULL,FOREIGN KEY(scan_session_id) REFERENCES scan_sessions(id));
CREATE TABLE IF NOT EXISTS recovered_files(id INTEGER PRIMARY KEY,candidate_id INTEGER NOT NULL,path TEXT NOT NULL,recovered_size INTEGER NOT NULL,status TEXT NOT NULL,confidence TEXT NOT NULL,sha256 TEXT NOT NULL,FOREIGN KEY(candidate_id) REFERENCES recovery_candidates(id));
CREATE TABLE IF NOT EXISTS validation_results(id INTEGER PRIMARY KEY,recovered_file_id INTEGER NOT NULL,structurally_valid INTEGER NOT NULL,complete INTEGER NOT NULL,decoder_valid INTEGER,width INTEGER,height INTEGER,duration_seconds REAL,messages_json TEXT NOT NULL,FOREIGN KEY(recovered_file_id) REFERENCES recovered_files(id));
CREATE TABLE IF NOT EXISTS evidence_hashes(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,entity_type TEXT NOT NULL,entity_id INTEGER NOT NULL,algorithm TEXT NOT NULL,digest TEXT NOT NULL,created_utc TEXT NOT NULL,FOREIGN KEY(case_id) REFERENCES cases(id));
CREATE TABLE IF NOT EXISTS activity_logs(id INTEGER PRIMARY KEY,case_id INTEGER NOT NULL,event_utc TEXT NOT NULL,action TEXT NOT NULL,details_json TEXT NOT NULL,FOREIGN KEY(case_id) REFERENCES cases(id));
CREATE INDEX IF NOT EXISTS idx_devices_case ON devices(case_id);CREATE INDEX IF NOT EXISTS idx_acquisitions_case ON acquisitions(case_id);CREATE INDEX IF NOT EXISTS idx_acquisition_files_acquisition ON acquisition_files(acquisition_id);CREATE INDEX IF NOT EXISTS idx_images_case ON storage_images(case_id);CREATE INDEX IF NOT EXISTS idx_scans_case ON scan_sessions(case_id);CREATE INDEX IF NOT EXISTS idx_candidates_scan_offset ON recovery_candidates(scan_session_id,source_offset);CREATE INDEX IF NOT EXISTS idx_files_candidate ON recovered_files(candidate_id);CREATE INDEX IF NOT EXISTS idx_hashes_entity ON evidence_hashes(entity_type,entity_id);CREATE INDEX IF NOT EXISTS idx_activity_case_time ON activity_logs(case_id,event_utc);
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrades_existing_database_without_losing_cases() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("legacy.db");
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        connection
            .execute(
                "INSERT INTO cases(name,created_utc,updated_utc) VALUES('Existing','1','1')",
                [],
            )
            .unwrap();
        drop(connection);
        for _ in 0..2 {
            let db = CaseDatabase::open(&path).unwrap();
            assert_eq!(db.list_cases().unwrap()[0].name, "Existing");
            db.connection
                .prepare("SELECT source_path,original_path FROM recovered_files")
                .unwrap();
            db.connection
                .prepare("SELECT category FROM acquisition_files")
                .unwrap();
        }
    }
    #[test]
    fn creates_lists_and_shows_cases() {
        let mut db = CaseDatabase::open_in_memory().unwrap();
        let created = db.create_case("Lab Case", Some("synthetic only")).unwrap();
        assert_eq!(db.list_cases().unwrap(), vec![created.clone()]);
        assert_eq!(db.show_case(created.id).unwrap(), Some(created));
        assert_eq!(db.show_case(999).unwrap(), None);
    }

    #[test]
    fn reopened_directory_scan_keeps_warnings_without_fabricating_content_hashes() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("case.sqlite3");
        let mut db = CaseDatabase::open(&database).unwrap();
        let case = db.create_case("Partial directory scan", None).unwrap();
        db.persist_scan(
            case.id,
            Path::new("synthetic/source-directory"),
            4096,
            "",
            MediaType::Jpeg,
            r#"{"mode":"directory","warnings":["Skipped large.jpg (exceeds size limit)"]}"#,
            &[],
        )
        .unwrap();
        drop(db);

        let mut db = CaseDatabase::open(&database).unwrap();
        let snapshot = db.case_snapshot(case.id).unwrap();
        assert_eq!(snapshot.scans[0].status, "partial");
        assert_eq!(snapshot.acquisitions[0].status, "partial");
        assert_eq!(
            snapshot.scans[0].warnings,
            ["Skipped large.jpg (exceeds size limit)"]
        );
        assert_eq!(snapshot.images[0].sha256, None);
        let evidence_count: i64 = db
            .connection
            .query_row(
                "SELECT COUNT(*) FROM evidence_hashes WHERE entity_type='storage_image'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(evidence_count, 0);

        let digest = "0123456789abcdef".repeat(4);
        db.persist_scan(
            case.id,
            Path::new("synthetic/raw.img"),
            4096,
            &digest,
            MediaType::Jpeg,
            r#"{"warnings":[]}"#,
            &[],
        )
        .unwrap();
        drop(db);

        let db = CaseDatabase::open(&database).unwrap();
        let snapshot = db.case_snapshot(case.id).unwrap();
        assert_eq!(snapshot.scans[0].status, "completed");
        assert!(snapshot.scans[0].warnings.is_empty());
        assert_eq!(snapshot.images[0].sha256.as_deref(), Some(digest.as_str()));
        let stored_hashes: Vec<String> = db
            .connection
            .prepare("SELECT digest FROM evidence_hashes WHERE entity_type='storage_image'")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(stored_hashes, [digest]);
    }
    #[test]
    fn persists_complete_scan_graph_transactionally() {
        use openrecover_core::{RecoveryConfidence, RecoveryStatus, ValidationResult};
        let mut db = CaseDatabase::open_in_memory().unwrap();
        let case = db.resolve_case(None).unwrap();
        let result = RecoveredFile {
            path: "recovered/a.jpg".into(),
            source_path: Some("trash/a.jpg".into()),
            original_path: Some("Pictures/a.jpg".into()),
            source_offset: 4096,
            length: 12,
            media_type: MediaType::Jpeg,
            status: RecoveryStatus::Complete,
            confidence: RecoveryConfidence::Medium,
            sha256: "abc123".into(),
            provenance: "fixture.img".into(),
            validation: ValidationResult {
                structurally_valid: true,
                complete: true,
                decodable: None,
                width: Some(1),
                height: Some(1),
                duration_seconds: None,
                messages: vec!["synthetic".into()],
                confidence: RecoveryConfidence::Medium,
            },
        };
        let persisted = db
            .persist_scan(
                case.id,
                Path::new("fixture.img"),
                8192,
                "imagehash",
                MediaType::Jpeg,
                "{}",
                &[result],
            )
            .unwrap();
        assert_eq!(persisted.candidate_count, 1);
        let counts:(i64,i64,i64,i64)=db.connection.query_row("SELECT (SELECT COUNT(*) FROM scan_sessions),(SELECT COUNT(*) FROM recovery_candidates),(SELECT COUNT(*) FROM recovered_files),(SELECT COUNT(*) FROM validation_results)",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).unwrap();
        assert_eq!(counts, (1, 1, 1, 1));
        let snapshot = db.case_snapshot(case.id).unwrap();
        assert_eq!(snapshot.images.len(), 1);
        assert_eq!(snapshot.scans[0].candidate_count, 1);
        assert_eq!(snapshot.recovered_files[0].source_offset, 4096);
        assert_eq!(
            snapshot.recovered_files[0].source_path.as_deref(),
            Some("trash/a.jpg")
        );
        assert_eq!(
            snapshot.recovered_files[0].original_path.as_deref(),
            Some("Pictures/a.jpg")
        );
        assert!(snapshot.recovered_files[0].structurally_valid);
    }
}
