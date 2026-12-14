const MAGIC: &[u8; 4] = b"TSB1";

const FLAG_USE_CLIENT: u8 = 1 << 0;
const FLAG_USE_SERVER: u8 = 1 << 1;
const FLAG_SERVER_ONLY_IMPORT: u8 = 1 << 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnvSource {
    ProcessEnv = 1,
    ImportMetaEnv = 2,
}

impl EnvSource {
    pub const fn label(self) -> &'static str {
        match self {
            EnvSource::ProcessEnv => "process.env",
            EnvSource::ImportMetaEnv => "import.meta.env",
        }
    }

    fn from_byte(byte: u8) -> Option<EnvSource> {
        match byte {
            1 => Some(EnvSource::ProcessEnv),
            2 => Some(EnvSource::ImportMetaEnv),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvRead {
    pub source: EnvSource,
    pub variable: Option<String>,
    pub line: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileBoundaryFacts {
    pub is_use_client: bool,
    pub is_use_server: bool,
    pub imports_server_only: bool,
    pub env_reads: Vec<EnvRead>,
    pub re_export_specifiers: Vec<String>,
}

impl FileBoundaryFacts {
    pub fn is_empty(&self) -> bool {
        !self.is_use_client
            && !self.is_use_server
            && !self.imports_server_only
            && self.env_reads.is_empty()
            && self.re_export_specifiers.is_empty()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        let mut flags = 0u8;
        if self.is_use_client {
            flags |= FLAG_USE_CLIENT;
        }
        if self.is_use_server {
            flags |= FLAG_USE_SERVER;
        }
        if self.imports_server_only {
            flags |= FLAG_SERVER_ONLY_IMPORT;
        }
        out.push(flags);
        write_u32(&mut out, self.env_reads.len() as u32);
        for read in &self.env_reads {
            out.push(read.source as u8);
            write_u32(&mut out, read.line);
            match &read.variable {
                Some(name) => {
                    out.push(1);
                    write_string(&mut out, name);
                }
                None => out.push(0),
            }
        }
        write_u32(&mut out, self.re_export_specifiers.len() as u32);
        for specifier in &self.re_export_specifiers {
            write_string(&mut out, specifier);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<FileBoundaryFacts> {
        if bytes.len() < 5 || &bytes[..4] != MAGIC {
            return None;
        }
        let mut cursor = 4usize;
        let flags = *bytes.get(cursor)?;
        cursor += 1;
        let env_reads = decode_vec(bytes, &mut cursor, decode_env_read)?;
        let re_export_specifiers = decode_vec(bytes, &mut cursor, read_string)?;
        if cursor != bytes.len() {
            return None;
        }
        Some(FileBoundaryFacts {
            is_use_client: flags & FLAG_USE_CLIENT != 0,
            is_use_server: flags & FLAG_USE_SERVER != 0,
            imports_server_only: flags & FLAG_SERVER_ONLY_IMPORT != 0,
            env_reads,
            re_export_specifiers,
        })
    }
}

fn decode_vec<T>(
    bytes: &[u8],
    cursor: &mut usize,
    decode_item: fn(&[u8], &mut usize) -> Option<T>,
) -> Option<Vec<T>> {
    let count = read_u32(bytes, cursor)? as usize;
    let mut items = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        items.push(decode_item(bytes, cursor)?);
    }
    Some(items)
}

fn decode_env_read(bytes: &[u8], cursor: &mut usize) -> Option<EnvRead> {
    let source = EnvSource::from_byte(*bytes.get(*cursor)?)?;
    *cursor += 1;
    let line = read_u32(bytes, cursor)?;
    let has_name = *bytes.get(*cursor)?;
    *cursor += 1;
    let variable = match has_name {
        0 => None,
        1 => Some(read_string(bytes, cursor)?),
        _ => return None,
    };
    Some(EnvRead {
        source,
        variable,
        line,
    })
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let slice = bytes.get(*cursor..*cursor + 4)?;
    *cursor += 4;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    write_u32(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
}

fn read_string(bytes: &[u8], cursor: &mut usize) -> Option<String> {
    let len = read_u32(bytes, cursor)? as usize;
    let slice = bytes.get(*cursor..*cursor + len)?;
    *cursor += len;
    std::str::from_utf8(slice).ok().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{EnvRead, EnvSource, FileBoundaryFacts};

    #[test]
    fn round_trips_boundary_facts() {
        let facts = FileBoundaryFacts {
            is_use_client: true,
            is_use_server: false,
            imports_server_only: true,
            env_reads: vec![
                EnvRead {
                    source: EnvSource::ProcessEnv,
                    variable: Some("DATABASE_URL".to_owned()),
                    line: 4,
                },
                EnvRead {
                    source: EnvSource::ImportMetaEnv,
                    variable: None,
                    line: 9,
                },
            ],
            re_export_specifiers: vec!["./button".to_owned(), "./db".to_owned()],
        };
        let encoded = facts.encode();
        assert_eq!(FileBoundaryFacts::decode(&encoded), Some(facts));
        assert_eq!(FileBoundaryFacts::decode(b"SQL1\x00"), None);
    }
}
