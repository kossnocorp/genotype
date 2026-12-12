use genotype_lang_core_tree::GtlRender;
use genotype_lang_ts_config::{TsConfig, TsImportExt};
use genotype_lang_ts_tree::{TsModule, TsRenderContext};
use genotype_parser::{GtModuleParse, GtParseModule};
use genotype_tree::{GtImportName, GtImportReference, GtModule, GtSpan};
use miette::Diagnostic;
use serde::Serialize;
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MapperDiagnostic {
    message_text: String,
    start: usize,
    length: usize,
    code: u32,
}

impl MapperDiagnostic {
    fn new(span: GtSpan, message: impl ToString) -> Self {
        Self {
            message_text: message.to_string(),
            start: span.offset(),
            length: span.len(),
            code: 1,
        }
    }
}

#[derive(Serialize)]
struct Output {
    text: String,
    extension: &'static str,
    mappings: Vec<[usize; 5]>,
    diagnostics: Vec<MapperDiagnostic>,
}

// The host supplies one file at a time. With one wildcard, unbound names must
// come from that import; let TypeScript check that the other module exports them.
fn expand_wildcard(parse: &mut GtModuleParse) -> Result<(), MapperDiagnostic> {
    let mut wildcard = None;
    let mut bound: BTreeSet<_> = parse.resolve.exports.iter().map(|id| id.as_str()).collect();
    for (index, import) in parse.module.imports.iter().enumerate() {
        match &import.reference {
            GtImportReference::Glob(span) => {
                if wildcard.replace((index, *span)).is_some() {
                    return Err(MapperDiagnostic::new(
                        *span,
                        "Use named imports when importing from multiple wildcards in a content-mapped schema",
                    ));
                }
            }
            GtImportReference::Name(_, id) => {
                bound.insert(id.as_str());
            }
            GtImportReference::Names(_, names) => {
                bound.extend(names.iter().map(|name| match name {
                    GtImportName::Name(_, id) | GtImportName::Alias(_, _, id) => id.as_str(),
                }));
            }
        }
    }
    if let Some((index, span)) = wildcard {
        let names = parse
            .resolve
            .references
            .iter()
            .filter(|id| {
                !parse.resolve.generic_parameters.contains(*id) && bound.insert(id.as_str())
            })
            .map(|id| GtImportName::Name(id.as_span(), id.clone()))
            .collect();
        parse.module.imports[index].reference = GtImportReference::Names(span, names);
    }
    Ok(())
}

fn transform(file_name: &str, content: &str) -> Result<Output, MapperDiagnostic> {
    let mut parse = GtModule::parse(file_name.into(), content).map_err(|error| {
        let label = error.labels().and_then(|mut labels| labels.next());
        match label {
            Some(label) => MapperDiagnostic::new(
                (label.offset(), label.offset() + label.len()).into(),
                label.label().unwrap_or(&error.to_string()),
            ),
            None => MapperDiagnostic::new(GtSpan::default(), error),
        }
    })?;
    expand_wildcard(&mut parse)?;
    let mut config = TsConfig::default();
    config.lang.ext = TsImportExt::Genotype;
    let module = TsModule::convert(&parse.module, Default::default(), &config);
    let text = module
        .render(Default::default(), &mut TsRenderContext::new(&config.lang))
        .map_err(|err| MapperDiagnostic::new(GtSpan::default(), err))?;
    let mut mappings = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if let Some(decl) = line
            .strip_prefix("export interface ")
            .or_else(|| line.strip_prefix("export type "))
        {
            let name = decl.split([' ', '<', '=']).next().unwrap_or(decl);
            if let Some(id) = parse.resolve.exports.iter().find(|id| id.as_str() == name)
                && content.get(id.as_span().0..id.as_span().1) == Some(name)
            {
                mappings.push([
                    offset + line.len() - decl.len(),
                    name.len(),
                    id.0.offset(),
                    id.0.len(),
                    0,
                ]);
            }
        }
        offset += line.len();
    }
    Ok(Output {
        text,
        extension: ".ts",
        mappings,
        diagnostics: vec![],
    })
}

#[wasm_bindgen(js_name = transform)]
pub fn transform_js(file_name: &str, content: &str) -> Result<JsValue, JsError> {
    let output = transform(file_name, content).unwrap_or_else(|diagnostic| Output {
        text: "export {};".into(),
        extension: ".ts",
        mappings: vec![],
        diagnostics: vec![diagnostic],
    });
    Ok(serde_wasm_bindgen::to_value(&output)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_supplied_text_and_preserves_import_filenames() {
        let content =
            "// caf\u{e9}\nuse ./Person/Person\nEnvelope<T>: { sender: Person, payload: T }";
        let output = transform("not-on-disk.type", content).unwrap();
        assert!(
            output
                .text
                .contains(r#"import type { Person } from "./Person.type";"#)
        );
        assert!(output.text.contains("export interface Envelope<T>"));
        assert!(output.text.contains("payload: T;"));
        let [[generated, len, original, original_len, 0]] = output.mappings[..] else {
            panic!("Unexpected mappings: {:?}", output.mappings);
        };
        assert_eq!(&output.text[generated..generated + len], "Envelope");
        assert_eq!(&content[original..original + original_len], "Envelope");
    }

    #[test]
    fn wildcard_only_imports_free_references() {
        let content = "use ./people/*\nuse ./other/Other\nLocal: string\nEnvelope<T>: { sender: Person, other: Other, value: T, local: Local, recipient: Person }";
        let output = transform("main.type", content).unwrap();
        assert!(
            output
                .text
                .contains(r#"import type { Person } from "./people.type";"#)
        );
    }

    #[test]
    fn syntax_error_points_into_the_original_file() {
        let content = "// caf\u{e9}\nBroken: { name: @ }";
        let Err(diagnostic) = transform("broken.type", content) else {
            panic!("Expected an error");
        };
        assert!(diagnostic.start >= "// caf\u{e9}\n".len());
        assert!(diagnostic.start + diagnostic.length <= content.len());
        assert!(!diagnostic.message_text.is_empty());
    }
}
