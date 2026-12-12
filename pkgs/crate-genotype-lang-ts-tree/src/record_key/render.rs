use crate::prelude::internal::*;

impl<'context> GtlRender<'context, TsRenderTypes> for TsRecordKey {
    fn render(
        &self,
        _state: TsRenderState,
        context: &mut TsRenderContext,
    ) -> TsRenderResult<String> {
        if context.is_zod_mode() {
            return Ok(match self {
                TsRecordKey::Reference(reference) => {
                    reference.render(Default::default(), context)?
                }
                TsRecordKey::BooleanReference(_, _) => "z.enum([\"true\", \"false\"])".into(),
                TsRecordKey::String => "z.string()".into(),
                TsRecordKey::Number => "z.number()".into(),
                TsRecordKey::Boolean => "z.enum([\"true\", \"false\"])".into(),
            });
        }

        Ok(match self {
            TsRecordKey::Reference(reference) if context.config.ext == TsImportExt::Genotype => {
                // A mapper only sees one file. Let TS resolve imported (possibly branded) boolean keys.
                let key = reference.render(Default::default(), context)?;
                format!("{key} extends boolean ? `${{boolean}}` : {key}")
            }
            TsRecordKey::Reference(reference) => reference.render(Default::default(), context)?,
            TsRecordKey::BooleanReference(reference, branded) => {
                if *branded {
                    "`${boolean}`".into()
                } else {
                    format!("`${{{}}}`", reference.render(Default::default(), context)?)
                }
            }
            TsRecordKey::String => "string".into(),
            TsRecordKey::Number => "number".into(),
            TsRecordKey::Boolean => "`${boolean}`".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use insta::assert_snapshot;

    #[test]
    fn test_render() {
        assert_snapshot!(
            render_node(Tst::record_key_reference(Tst::reference("AddressId"))),
            @"AddressId"
        );

        assert_snapshot!(
            render_node(Tst::record_key_string()),
            @"string"
        );

        assert_snapshot!(
            render_node(Tst::record_key_number()),
            @"number"
        );

        assert_snapshot!(
            render_node(Tst::record_key_boolean()),
            @"`${boolean}`"
        );
    }

    #[test]
    fn test_render_zod() {
        let mut context = Tst::render_context_zod();

        assert_snapshot!(
            render_node_with(Tst::record_key_reference(Tst::reference("AddressId")), &mut context),
            @"AddressId"
        );

        assert_snapshot!(
            render_node_with(Tst::record_key_string(), &mut context),
            @"z.string()"
        );

        assert_snapshot!(
            render_node_with(Tst::record_key_number(), &mut context),
            @"z.number()"
        );

        assert_snapshot!(
            render_node_with(Tst::record_key_boolean(), &mut context),
            @"z.enum([\"true\", \"false\"])"
        );
    }
}
