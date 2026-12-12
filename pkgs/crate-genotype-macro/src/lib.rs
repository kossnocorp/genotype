use futures::executor::block_on;
use genotype_backend::prelude::*;
use genotype_lang_core_project::{GtlCompiler, GtlDistFile};
use genotype_lang_rs_project::RsCompiler;
use genotype_project::{GtProject, GtpConfig, GtpModule, GtpModuleError};
use genotype_project_core::prelude::*;
use miette::{IntoDiagnostic, Result, WrapErr, ensure, miette};
use proc_macro2::TokenStream;
use quote::quote;
use std::{collections::BTreeMap, path::PathBuf};
use syn::{Item, LitStr, parse_macro_input};

/// Imports a `.type` file and its local dependencies relative to `CARGO_MANIFEST_DIR`.
/// Invoke once inside a module to keep the generated names together.
#[proc_macro]
pub fn import_types(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let path = parse_macro_input!(input as LitStr);
    expand(&path.value())
        .unwrap_or_else(|err| syn::Error::new(path.span(), format!("{err:?}")).to_compile_error())
        .into()
}

fn expand(path: &str) -> Result<TokenStream> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").into_diagnostic()?)
        .canonicalize()
        .into_diagnostic()?;
    let entry = manifest.join(path);
    ensure!(
        entry.extension().is_some_and(|ext| ext == "type"),
        "Expected a .type file: {path}"
    );
    let entry = entry
        .canonicalize()
        .into_diagnostic()
        .wrap_err_with(|| format!("Cannot load `{path}`"))?;
    let root = manifest
        .ancestors()
        .find(|dir| entry.starts_with(dir))
        .ok_or_else(|| miette!("Schema and crate must be on the same filesystem volume"))?;
    let root: GtpCwdRelativePath = GtpCwdRelativeOrAbsoluteStringPath::from(
        root.to_str()
            .ok_or_else(|| miette!("Non-UTF-8 schema directory"))?,
    )
    .try_into()?;
    let entry: GtpCwdRelativePath = GtpCwdRelativeOrAbsoluteStringPath::from(
        entry
            .to_str()
            .ok_or_else(|| miette!("Non-UTF-8 schema path"))?,
    )
    .try_into()?;
    let backend = GtbSystem::new(&".".into())?;
    let mut config = GtpConfig::from_root("types", root.as_str());
    config.rs.common.enabled = true;
    config.package = false;
    config.warning_comment = false;
    let project = GtProject::try_new(
        backend.cwd_path().clone(),
        "types".into(),
        "genotype.toml".into(),
        config,
    )?;
    let project = block_on(backend.load_modules(project, vec![entry.into()]))?;

    let mut tracking = TokenStream::new();
    for (path, module) in project.modules() {
        if let GtpModule::Error(_, error) = module {
            if let GtpModuleError::Parse {
                error, source_code, ..
            } = error
            {
                return Err(miette::Report::new(error.clone())
                    .with_source_code(miette::NamedSource::new(
                        path.to_string(),
                        source_code.clone(),
                    ))
                    .wrap_err(format!("Invalid Genotype schema `{path}`")));
            }
            return Err(miette::Report::new(error.clone()));
        }
        let absolute = backend.cwd_path().as_path().join(path.to_path_buf());
        let file = absolute
            .to_str()
            .ok_or_else(|| miette!("Non-UTF-8 schema path: {path}"))?;
        tracking.extend(quote!(
            const _: &str = include_str!(#file);
        ));
    }
    let compiler = RsCompiler::new(&project);
    let dist = compiler
        .compile()
        .map_err(|err| miette!("{err}"))?
        .ok_or_else(|| miette!("Rust target not enabled"))?;
    let mut files = BTreeMap::new();
    for file in dist.files {
        match file {
            GtlDistFile::Generated(file) => {
                files.insert(file.path.to_path_buf(), file.source_code.content);
            }
            GtlDistFile::Error(error) => return Err(miette!("{}", error.message)),
        }
    }
    let modules = inline_module(
        &files,
        compiler
            .config()
            .pkg_src_path()
            .to_path_buf()
            .join("mod.rs"),
    )?;
    Ok(quote!(#tracking #modules))
}

// Inline the Rust backend's own module tree rather than writing it out for rustc.
fn inline_module(files: &BTreeMap<PathBuf, String>, path: PathBuf) -> Result<syn::File> {
    let source = files
        .get(&path)
        .ok_or_else(|| miette!("Missing generated module `{}`", path.display()))?;
    let mut file = syn::parse_file(source)
        .into_diagnostic()
        .wrap_err_with(|| format!("Invalid generated Rust in `{}`", path.display()))?;
    if !path.ends_with("mod.rs") {
        return Ok(file);
    }
    for item in &mut file.items {
        if let Item::Mod(module) = item
            && module.content.is_none()
        {
            let child = path.with_file_name(module.ident.to_string());
            let leaf = child.with_extension("rs");
            let index = child.join("mod.rs");
            ensure!(
                !(files.contains_key(&leaf) && files.contains_key(&index)),
                "Conflicting Rust module paths: `{}` and `{}`",
                leaf.display(),
                index.display()
            );
            let child = inline_module(
                files,
                if files.contains_key(&leaf) {
                    leaf
                } else {
                    index
                },
            )?;
            module.attrs.extend(child.attrs);
            module.content = Some((Default::default(), child.items));
            module.semi = None;
        }
    }
    Ok(file)
}
