pub mod error;
pub mod hash;
pub mod intervals;
pub mod ring_buffer;
pub mod sparse;
pub mod state_db;

pub use error::{Result, StorageError};
pub use hash::{blake3_file, encode_hex, sha256_file, verify_sha256};
pub use intervals::{ByteIntervalSet, ByteRange};
pub use ring_buffer::WriteCoalescer;
pub use sparse::{staging_path_for, SparseStagingFile};
pub use state_db::{epoch_now, validate_resume_metadata, PersistedStatus, PersistedTask, StateStore};
