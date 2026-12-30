use super::*;
use std::collections::BTreeSet;

pub type ValidateMemory<'a> = dyn Fn(&str, &Files) -> std::result::Result<(), String> + 'a;

enum Sources<'a> {
    Read(&'a Files),
    Edit(&'a mut Files),
}
impl std::ops::Deref for Sources<'_> {
    type Target = Files;
    fn deref(&self) -> &Files {
        match self {
            Self::Read(f) => f,
            Self::Edit(f) => f,
        }
    }
}
impl Sources<'_> {
    fn write(&mut self) -> Result<&mut Files> {
        match self {
            Self::Read(_) => Err(Error::bad("읽기 전용 문서입니다.")),
            Self::Edit(f) => Ok(f),
        }
    }
}

struct Memory<'a> {
    files: Sources<'a>,
    name: &'a str,
    validate: &'a ValidateMemory<'a>,
}

impl Store for Memory<'_> {
    fn title(&self) -> &str {
        self.name
    }
    fn kind(&self, path: &str) -> Result<Option<Kind>> {
        if self.files.contains_key(path) {
            return Ok(Some(Kind::File));
        }
        let prefix = join(path, "");
        let directory = self
            .files
            .range(prefix.clone()..)
            .next()
            .is_some_and(|(key, _)| key.starts_with(&prefix));
        Ok(directory.then_some(Kind::Directory))
    }
    fn entries(&self, path: &str) -> Result<Vec<String>> {
        let prefix = join(path, "");
        let names: BTreeSet<_> = self
            .files
            .range(prefix.clone()..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .filter_map(|(k, _)| k[prefix.len()..].split('/').next())
            .map(String::from)
            .collect();
        Ok(names.into_iter().collect())
    }
    fn resource_digest(&self, path: &str) -> Option<String> {
        self.files
            .get(path)
            .filter(|b| b.len() <= 8 * 1024 * 1024)
            .map(|b| digest(b))
    }
    fn snapshot(&self, path: &str) -> Result<Snapshot> {
        if self.kind(path)? == Some(Kind::Directory) {
            return Err(Error::invalid_file());
        }
        Snapshot::new(self.files.get(path).map(Vec::as_slice))
    }
    fn save(&mut self, path: &str, expected: &Snapshot, bytes: &[u8]) -> Result<()> {
        if self.snapshot(path)?.version != expected.version {
            return Err(Error::stale(path));
        }
        self.files.write()?.insert(path.to_string(), bytes.to_vec());
        Ok(())
    }
    fn validate(&self, next: &str) -> std::result::Result<(), String> {
        (self.validate)(next, &self.files)
    }
    fn publish(
        &mut self,
        path: &str,
        files: &Files,
        register: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        if self.kind(path)?.is_some() {
            return Err(Error::bad(
                "이미 존재하는 폴더입니다. 새 폴더를 선택하세요.",
            ));
        }
        for (file, bytes) in files {
            self.files.write()?.insert(join(path, file), bytes.clone());
        }
        if let Err(err) = register(self) {
            for file in files.keys() {
                self.files.write()?.remove(&join(path, file));
            }
            return Err(err);
        }
        Ok(())
    }
}

/// Studio commits the updated map and catalogue together in its storage transaction.
pub fn request_memory(
    files: &mut Files,
    name: &str,
    mdx: bool,
    input: &Value,
    validate: &ValidateMemory<'_>,
) -> Result<Value> {
    execute(
        &mut Memory {
            files: Sources::Edit(files),
            name,
            validate,
        },
        mdx,
        input,
    )
}

/// Returns the workspace-relative folder and the file relative to that folder.
pub fn preview_memory(files: &Files, mdx: bool, input: &Value) -> Result<(String, String)> {
    preview(
        &Memory {
            files: Sources::Read(files),
            name: "",
            validate: &|_, _| Ok(()),
        },
        mdx,
        input,
    )
}
