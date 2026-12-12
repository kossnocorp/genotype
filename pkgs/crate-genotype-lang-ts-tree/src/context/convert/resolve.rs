use crate::prelude::internal::*;

impl TsConvertContext {
    pub fn resolve_path(&self, path: &GtPath) -> String {
        // [TODO] Refactor `resolve_path` between Python, Rust and TypeScript
        if let Some((package_path, inner_path)) = path.package_path() {
            if let Some(dependency) = self.dependencies_config.get(&package_path) {
                match inner_path {
                    Some(inner_path) => format!("{dependency}/{inner_path}"),
                    None => dependency.to_owned(),
                }
            } else {
                path.source_str().to_owned()
            }
        } else {
            let path = self
                .resolve
                .paths
                .get(path)
                .unwrap_or(path)
                .source_str()
                .to_owned();
            if self.source_paths {
                path
            } else {
                self.naming.format_module_path(&path)
            }
        }
    }

    pub fn resolve_glob(&self, import: &GtImport) -> String {
        // [TODO] Add errors to TS convert!
        self.resolve.globs.get(&import.path).unwrap().clone()
    }

    pub fn resolve_identifier(&self, identifier: &GtIdentifier) -> String {
        self.resolve
            .identifiers
            .get(identifier)
            .unwrap_or(identifier)
            .1
            .to_string()
    }

    pub fn resolve_boolean_record_key_branded(&self, id: &GtReferenceId) -> Option<bool> {
        self.resolve.boolean_record_key_branded.get(id).copied()
    }
}
